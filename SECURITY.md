# Security Policy

## Supported versions

| Version | Rust | Supported |
| --- | --- | --- |
| 0.1.0-beta.1 | 1.85+ | Yes |

## What this crate reads

`detect_file` and `detect_directory` read local paths the caller supplies. They do not fetch a URL. A path that contains a NUL byte is rejected. Directory scans skip symbolic links. Files larger than the configured limit (5 MiB by default) are rejected. PDF and Office files are reported as binary and their bytes are not scored as text.

## Reporting a vulnerability

Email **contact@rumenx.com**. Do not open a public GitHub issue for a security report.

Include what you found, how to reproduce it, and the impact you see. We aim to acknowledge the report within two business days.
