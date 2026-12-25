# Security

Please do not open an issue for a fault that could harm the people who use an app. Report it
[in private on GitHub](https://github.com/yappologistic/rusty-glass/security/advisories/new). If
that page is not open to you, open an issue that only says you have found something, without how it
works, and you will be asked for the rest in private.

Fixes go to the newest commit of `main`. There are no releases yet, so older commits get none.

What to expect of this crate:

- It has no `unsafe` code, which the compiler enforces, and Rune is its only dependency.
- It opens no files and no connections, and starts no programs. Of the page behind the
  glass it reads back a picture a few texels wide, to know how bright it is, and only for
  `Piece::adapts`.
- Numbers from an app may be anything. A crash, a hang or memory that grows without end because of
  one is a fault worth reporting.

Windows, input, fonts and images are Rune's part. It has a [security
policy](https://github.com/anomalyco/rune/blob/fe9b5cfd5409a32d66958d3ecad4645197ae2c75/SECURITY.md)
of its own.
