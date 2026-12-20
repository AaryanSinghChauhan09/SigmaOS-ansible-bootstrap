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

- [SigmaOS-wifi](https://github.com/AaryanSinghChauhan09/SigmaOS-wifi) — Wi-Fi management- [SigmaOS-clipboard-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-clipboard-manager) — clipboard manager

## Commands

`sigmaos-ansible-bootstrap` — Audio volume control.

- `set/mute/list/defaults`
- State persists under `$XDG_STATE_HOME/sigmaos/` or `$XDG_CONFIG_HOME/sigmaos/`.
