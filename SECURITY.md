# Security policy

LightFXP handles credentials and talks to untrusted servers, so security reports are taken seriously.

## Reporting a vulnerability

Please do not open a public issue for a vulnerability. Open a **confidential issue** on the project tracker instead, and include:

- the LightFXP version or commit,
- the operating system,
- what an attacker can do and what they need (for example: a malicious server the user connects to),
- steps or a transcript that reproduce it.

There is no released version yet, so there are no supported versions to list. Until the first release, fixes land on the main branch only.

## In scope

- Memory safety, panics or hangs triggered by server responses, directory listings or imported files.
- Anything that leaks credentials, private keys or the vault contents, including into logs.
- TLS or SSH verification that can be bypassed without the user explicitly opting in for that site.
- A server redirecting data connections to third parties when the site has not enabled it.

## Out of scope

- Weak cryptography on a site the user has explicitly flagged as legacy.
- Unencrypted FTP: it is supported on purpose and labelled as such.
