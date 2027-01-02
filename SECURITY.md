# Security

## Reporting a problem

Report it in private, with **Report a vulnerability** on the [Security page](https://github.com/eleatools/viewr-ops/security) of the repository, rather than in a public issue. Fixes are made to the latest version.

## What viewr-ops does and does not do

- It has no `unsafe` code of its own, opens no connection, starts no program and touches no files. Its only direct dependencies are viewr and viewr-kit, which do neither.
- It accepts any numbers, however large, and values that are not numbers.
- Characters that could hide or reverse text are shown as dots, and only the first thousand characters of a text are drawn.
- It writes to the clipboard only when the user copies a line or bytes.
