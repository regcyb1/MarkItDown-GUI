# Security policy

DocDrop opens untrusted documents, so we take parsing bugs seriously.

## Reporting

Please **do not open a public issue** for security problems. Use GitHub's
[private vulnerability reporting](https://github.com/regcyb1/MarkItDown-GUI/security/advisories/new).
Include the DocDrop version, your OS and, if possible, a minimal file that triggers the problem.
We aim to reply within 7 days.

## Scope

In scope: crashes, hangs or excessive memory on crafted files, zip bombs, path traversal, anything that
writes outside the chosen output folder, executes content from a document, or sends data over the network.

Known limitation: the built-in converters have no time limit yet, so a crafted file can keep the CPU busy.
