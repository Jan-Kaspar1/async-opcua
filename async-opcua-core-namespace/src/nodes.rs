//! The nodes of the core namespace as data.
//!
//! The generated code builds 5,118 nodes with one function each, about 5 MB in a finished program.
//! `nodes.bin` holds the same nodes in OPC UA binary, compressed with deflate. The generated code is
//! compiled for the tests only, which compare the two. After a new run of `async-opcua-codegen`:
//!
//! ```text
//! WRITE_CORE_NODES=1 cargo test -p async-opcua-core-namespace
//! ```

use std::io::{Cursor, Read};

use opcua_nodes::{
    Base, DataType, EventNotifier, ImportedItem, ImportedReference, Method, NodeSetImport,
    NodeSetNamespaceMapper, NodeType, Object, ObjectType, ReferenceType, Variable, VariableType,
};
use opcua_types::{
    BinaryDecodable, Context, ContextOwned, DataTypeDefinition, DataValue, DecodingOptions,
    EncodingResult, EnumDefinition, Error, LocalizedText, NamespaceMap, NodeClass, NodeId,
    QualifiedName, StructureDefinition, UAString, Variant,
};

const NAMESPACE: &str = "http://opcfoundation.org/UA/";
const NODES: &[u8] = include_bytes!("nodes.bin");

/// The nodes that every OPC UA server has.
pub struct CoreNamespace;

impl NodeSetImport for CoreNamespace {
    fn register_namespaces(&self, map: &mut NodeSetNamespaceMapper) {
        map.add_namespace(NAMESPACE, 0);
    }

    fn get_own_namespaces(&self) -> Vec<String> {
        vec![NAMESPACE.to_owned()]
    }

    // All nodes, types and references are in namespace 0, which is 0 on every server: nothing to map.
    fn load<'a>(
        &'a self,
        _namespaces: &'a NodeSetNamespaceMapper,
    ) -> Box<dyn Iterator<Item = ImportedItem> + 'a> {
        let bytes =
            miniz_oxide::inflate::decompress_to_vec(NODES).expect("nodes.bin is compressed whole");
        Box::new(Items {
            left: u32::from_le_bytes(bytes[..4].try_into().expect("four bytes")),
            stream: Cursor::new(bytes.into()),
            context: context(),
        })
    }
}

/// The standard's type dictionaries are longer than what a server takes in a message.
fn context() -> ContextOwned {
    ContextOwned::new_default(
        NamespaceMap::new(),
        DecodingOptions {
            max_string_length: usize::MAX,
            max_byte_string_length: usize::MAX,
            max_array_length: usize::MAX,
            ..DecodingOptions::default()
        },
    )
}

struct Items {
    left: u32,
    stream: Cursor<Box<[u8]>>,
    context: ContextOwned,
}

impl Iterator for Items {
    type Item = ImportedItem;

    fn next(&mut self) -> Option<ImportedItem> {
        self.left = self.left.checked_sub(1)?;
        if self.stream.position() == 0 {
            self.stream.set_position(4);
        }
        // The file is part of the program, and the tests read all of it.
        Some(item(&mut self.stream, &self.context.context()).expect("nodes.bin holds whole nodes"))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left as usize, Some(self.left as usize))
    }
}

fn item<S: Read>(s: &mut S, ctx: &Context<'_>) -> EncodingResult<ImportedItem> {
    let node = node(s, ctx)?;
    let count = u32::decode(s, ctx)?;
    let references = (0..count)
        .map(|_| {
            Ok(ImportedReference {
                target_id: NodeId::decode(s, ctx)?,
                type_id: NodeId::decode(s, ctx)?,
                is_forward: bool::decode(s, ctx)?,
            })
        })
        .collect::<EncodingResult<_>>()?;
    Ok(ImportedItem { node, references })
}

fn node<S: Read>(s: &mut S, ctx: &Context<'_>) -> EncodingResult<NodeType> {
    let class = NodeClass::decode(s, ctx)?;
    let base = Base::new_full(
        NodeId::decode(s, ctx)?,
        class,
        QualifiedName::decode(s, ctx)?,
        text(s, ctx)?,
        optional(s, ctx, text)?,
        optional(s, ctx, u32::decode)?,
        optional(s, ctx, u32::decode)?,
    );
    Ok(match class {
        NodeClass::Object => {
            Object::new_full(base, EventNotifier::from_bits_truncate(u8::decode(s, ctx)?)).into()
        }
        NodeClass::ObjectType => ObjectType::new_full(base, bool::decode(s, ctx)?).into(),
        NodeClass::ReferenceType => ReferenceType::new_full(
            base,
            bool::decode(s, ctx)?,
            bool::decode(s, ctx)?,
            optional(s, ctx, text)?,
        )
        .into(),
        NodeClass::Variable => Variable::new_full(
            base,
            NodeId::decode(s, ctx)?,
            bool::decode(s, ctx)?,
            i32::decode(s, ctx)?,
            value(s, ctx)?,
            u8::decode(s, ctx)?,
            u8::decode(s, ctx)?,
            optional(s, ctx, dimensions)?,
            optional(s, ctx, f64::decode)?,
        )
        .into(),
        NodeClass::VariableType => VariableType::new_full(
            base,
            NodeId::decode(s, ctx)?,
            bool::decode(s, ctx)?,
            i32::decode(s, ctx)?,
            Some(value(s, ctx)?),
            optional(s, ctx, dimensions)?,
        )
        .into(),
        NodeClass::DataType => {
            DataType::new_full(base, bool::decode(s, ctx)?, optional(s, ctx, definition)?).into()
        }
        NodeClass::Method => {
            Method::new_full(base, bool::decode(s, ctx)?, bool::decode(s, ctx)?).into()
        }
        NodeClass::View | NodeClass::Unspecified => {
            return Err(Error::decoding("The core namespace has no such node"))
        }
    })
}

fn optional<S: Read, T>(
    s: &mut S,
    ctx: &Context<'_>,
    decode: impl FnOnce(&mut S, &Context<'_>) -> EncodingResult<T>,
) -> EncodingResult<Option<T>> {
    bool::decode(s, ctx)?.then(|| decode(s, ctx)).transpose()
}

/// Both strings, because the OPC UA encoding of a text makes no difference between "" and null.
fn text<S: Read>(s: &mut S, ctx: &Context<'_>) -> EncodingResult<LocalizedText> {
    Ok(LocalizedText {
        locale: UAString::decode(s, ctx)?,
        text: UAString::decode(s, ctx)?,
    })
}

fn value<S: Read>(s: &mut S, ctx: &Context<'_>) -> EncodingResult<DataValue> {
    let value = optional(s, ctx, Variant::decode)?;
    Ok(value.map_or_else(DataValue::null, DataValue::new_now))
}

fn dimensions<S: Read>(s: &mut S, ctx: &Context<'_>) -> EncodingResult<Vec<u32>> {
    let count = u32::decode(s, ctx)?;
    (0..count).map(|_| u32::decode(s, ctx)).collect()
}

fn definition<S: Read>(s: &mut S, ctx: &Context<'_>) -> EncodingResult<DataTypeDefinition> {
    Ok(if bool::decode(s, ctx)? {
        StructureDefinition::decode(s, ctx)?.into()
    } else {
        EnumDefinition::decode(s, ctx)?.into()
    })
}

#[cfg(test)]
mod tests {
    use opcua_types::{BinaryEncodable, NumericRange, TimestampsToReturn};

    use super::*;
    use crate::generated;

    struct Writer<'a>(Vec<u8>, Context<'a>);

    impl Writer<'_> {
        fn put(&mut self, value: &impl BinaryEncodable) {
            value.encode(&mut self.0, &self.1).unwrap();
        }

        fn optional<T>(&mut self, value: Option<T>, put: impl FnOnce(&mut Self, T)) {
            self.put(&value.is_some());
            if let Some(value) = value {
                put(self, value);
            }
        }

        fn text(&mut self, text: &LocalizedText) {
            self.put(&text.locale);
            self.put(&text.text);
        }

        fn dimensions(&mut self, dimensions: Option<Vec<u32>>) {
            self.optional(dimensions, |w, d| {
                w.put(&(d.len() as u32));
                d.iter().for_each(|d| w.put(d));
            });
        }

        fn item(&mut self, item: &ImportedItem) {
            let base = item.node.as_node();
            self.put(&base.node_class());
            self.put(base.node_id());
            self.put(base.browse_name());
            self.text(base.display_name());
            self.optional(base.description(), Self::text);
            self.optional(base.write_mask(), |w, m| w.put(&m.bits()));
            self.optional(base.user_write_mask(), |w, m| w.put(&m.bits()));
            match &item.node {
                NodeType::Object(n) => self.put(&n.event_notifier().bits()),
                NodeType::ObjectType(n) => self.put(&n.is_abstract()),
                NodeType::ReferenceType(n) => {
                    self.put(&n.symmetric());
                    self.put(&n.is_abstract());
                    self.optional(n.inverse_name(), |w, t| w.text(&t));
                }
                NodeType::Variable(n) => {
                    self.put(&n.data_type());
                    self.put(&n.historizing());
                    self.put(&n.value_rank());
                    let value = n.value(
                        TimestampsToReturn::Neither,
                        &NumericRange::None,
                        &Default::default(),
                        0.0,
                    );
                    self.optional(value.value, |w, v| w.put(&v));
                    self.put(&n.access_level().bits());
                    self.put(&n.user_access_level().bits());
                    self.dimensions(n.array_dimensions());
                    self.optional(n.minimum_sampling_interval(), |w, i| w.put(&i));
                }
                NodeType::VariableType(n) => {
                    self.put(n.data_type());
                    self.put(&n.is_abstract());
                    self.put(&n.value_rank());
                    self.optional(n.value().and_then(|v| v.value.as_ref()), |w, v| w.put(v));
                    self.dimensions(n.array_dimensions());
                }
                NodeType::DataType(n) => {
                    self.put(&n.is_abstract());
                    self.optional(n.data_type_definition(), |w, d| match d {
                        DataTypeDefinition::Structure(d) => {
                            w.put(&true);
                            w.put(d);
                        }
                        DataTypeDefinition::Enum(d) => {
                            w.put(&false);
                            w.put(d);
                        }
                    });
                }
                NodeType::Method(n) => {
                    self.put(&n.executable());
                    self.put(&n.user_executable());
                }
                NodeType::View(_) => panic!("the core namespace has no views"),
            }
            self.put(&(item.references.len() as u32));
            for reference in &item.references {
                self.put(&reference.target_id);
                self.put(&reference.type_id);
                self.put(&reference.is_forward);
            }
        }
    }

    fn items(import: &impl NodeSetImport) -> Vec<ImportedItem> {
        let mut namespaces = NamespaceMap::new();
        let mut map = NodeSetNamespaceMapper::new(&mut namespaces);
        import.register_namespaces(&mut map);
        import.load(&map).collect()
    }

    fn written(items: &[ImportedItem]) -> Vec<u8> {
        let context = context();
        let mut writer = Writer(
            (items.len() as u32).to_le_bytes().to_vec(),
            context.context(),
        );
        items.iter().for_each(|item| writer.item(item));
        writer.0
    }

    /// All fields of a node. The time of a value is the moment it was made. Inside a value the wire
    /// makes no difference between "" and null in a text, nor between no and zero dimensions.
    fn shown(item: &ImportedItem) -> String {
        let shown = format!("{item:?}");
        let mut out = String::new();
        let mut rest = shown.as_str();
        while let Some((before, after)) = rest.split_once("_timestamp: Some(") {
            out.push_str(before);
            let end = after.find("), ").expect("the end of a time");
            rest = &after[end..];
        }
        out.push_str(rest);
        out.replace("UAString { value: Some(\"\") }", "UAString { value: None }")
            .replace("array_dimensions: Some([])", "array_dimensions: None")
    }

    #[test]
    fn the_data_holds_the_generated_nodes() {
        let generated = items(&generated::CoreNamespace);
        let wanted = written(&generated);
        if std::env::var_os("WRITE_CORE_NODES").is_some() {
            let packed = miniz_oxide::deflate::compress_to_vec(&wanted, 10);
            std::fs::write(
                concat!(env!("CARGO_MANIFEST_DIR"), "/src/nodes.bin"),
                packed,
            )
            .unwrap();
            return;
        }
        let advice = "nodes.bin is not up to date: run the tests with WRITE_CORE_NODES=1";
        let kept = miniz_oxide::inflate::decompress_to_vec(NODES).expect(advice);
        assert!(kept == wanted, "{advice}");

        let read = items(&CoreNamespace);
        assert_eq!(read.len(), generated.len());
        for (read, generated) in read.iter().zip(&generated) {
            assert_eq!(shown(read), shown(generated));
        }
        assert!(written(&read) == wanted, "a node changed on the way");
    }

    #[test]
    fn the_namespace_is_the_generated_one() {
        assert_eq!(
            CoreNamespace.get_own_namespaces(),
            generated::CoreNamespace.get_own_namespaces()
        );
    }
}
