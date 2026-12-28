# The published release with a few patches

The branch `patched/<version>` is the async-opcua release of that version with the commits below on
top, one commit for each patch, each with a test that fails without it. `master` follows the
original project and carries no patch. Use the branch by commit:

```toml
async-opcua = { git = "https://github.com/Jan-Kaspar1/async-opcua", rev = "<commit>" }
```

| Commit | What it changes | API |
|---|---|---|
| Accept the ConditionId select clause | A client selects a ConditionId as OPC 10000-9 5.5.2 says, with an empty or a null browse path (two commits) | none |
| Deliver refresh events | A `where` clause never holds back the events of a ConditionRefresh (OPC 10000-9 4.5) | none |
| Separate queue sizes for event items | Queue size 0 is the server's default for events, 1 its minimum | `SubscriptionLimits::min_event_queue_size`, `default_event_queue_size` |
| One event for several notifiers | Each monitored item gets it once | `SubscriptionEventNotifier::notify_nodes` |
| Index range applied once | A monitored item with an index range gets its value | `CreateMonitoredItem::value_to_read` |
| Complete bare discovery paths | FindServers answers an address, not `/` | none |
| User certificate at login | An authenticator sees the whole certificate | `AuthManager::authenticate_x509_certificate` |
| Core namespace as data | The standard nodes come from a file of 0.14 MB in place of about 5 MB of code. After a new code generation: `WRITE_CORE_NODES=1 cargo test -p async-opcua-core-namespace` | none |

## Moving to the next release

1. Fetch the new release tag from https://github.com/FreeOpcUa/async-opcua and make
   `patched/<new version>` from it.
2. Cherry-pick the commits above. Drop each one whose test passes on the release without it.
3. Run `cargo test -p async-opcua -p async-opcua-server -p async-opcua-nodes -p async-opcua-core-namespace --all-features`,
   `cargo clippy --all-targets --all-features` and `cargo fmt --all --check`.
4. Name the new commit where the branch is used. Never rebase or delete a branch that is in use:
   builds name its commits.

## Licence

The code is licensed under MPL-2.0 (`LICENSE.md`), the changed files too. Whoever hands out a
program built from this branch says where its source is: this repository at the commit used.
