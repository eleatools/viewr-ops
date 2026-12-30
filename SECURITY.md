# Security

## Reporting a problem

Report it in private, with **Report a vulnerability** on the [Security page](https://github.com/eleatools/viewr-ops/security) of the repository, rather than in a public issue. Fixes are made to the latest version.

## What viewr-ops does and does not do

- It has no `unsafe` code of its own, opens no connection, starts no program and touches no files. viewr is its only direct dependency.
- It takes numbers as they come, also those that are enormous or not numbers at all, and draws what it can of them.
- Text is drawn on one line, with line breaks and characters that would hide or turn around a part of it shown as dots. That goes for what the views draw themselves, not for tooltips, which show the text as it is.
- A line, or bytes, go to the clipboard only when the user copies them.
