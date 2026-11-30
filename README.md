# SigmaOS-ansible-bootstrap

Volume manager component for SigmaOS

- **Category:** System Services
- **Engine:** sysadmin
- **Language:** Rust

## Build & Test

```sh
cargo build
cargo test
```

Part of the SigmaOS multi-repository component ecosystem.

## See Also

- [SigmaOS-wifi](../SigmaOS-wifi/README.md) — Wi-Fi management- [SigmaOS-clipboard-manager](../SigmaOS-clipboard-manager/README.md) — clipboard manager

## Commands

`sigmaos-ansible-bootstrap` — Audio volume control.

- `set/mute/list/defaults`
- State persists under `$XDG_STATE_HOME/sigmaos/` or `$XDG_CONFIG_HOME/sigmaos/`.
