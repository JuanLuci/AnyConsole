# rcheevos no AnyConsole

Cópia do [rcheevos](https://github.com/RetroAchievements/rcheevos) v12.5.0
(MIT, ver `LICENSE`): só `include/` e `src/`, sem os testes, o validador e a
integração com o RAIntegration (que é do Windows). Compila no `build.rs` do
`runtime/retro`, só pro Android, com `RC_CLIENT_SUPPORTS_HASH`. A cola com o
runtime fica em `../csrc/cheevos.c` e `../src/cheevos.rs`.

Pra atualizar: trocar `include/` e `src/` pelos da versão nova, tirar de novo
`rc_client_raintegration*`, `rc_client_external.c` e `module.modulemap`, e
conferir se as structs que a cola usa mudaram (`rc_client.h`).
