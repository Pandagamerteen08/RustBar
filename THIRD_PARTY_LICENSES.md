# Third-Party Licenses

RustBar is distributed under the MIT License (see [LICENSE](LICENSE)). It links the
following third-party Rust crates. Each entry lists the crate, the license it is used
under, and its copyright holder.

> **This file must be regenerated whenever `Cargo.lock` changes.**
>
> ```powershell
> cargo install cargo-license --locked
> cargo license --all-features --avoid-build-deps --avoid-dev-deps
> ```
>
> Then update the table and the license texts below. The list below reflects the
> dependencies of `v0.1.0`; direct dependencies are `windows`, `windows-sys`, `serde`
> and `serde_json`.

## Summary

| Crate | Version line | License | Copyright |
| --- | --- | --- | --- |
| `windows` | 0.101 | MIT OR Apache-2.0 | Copyright (c) Microsoft Corporation |
| `windows-sys` | 0.6x | MIT OR Apache-2.0 | Copyright (c) Microsoft Corporation |
| `windows-core` | 0.101 | MIT OR Apache-2.0 | Copyright (c) Microsoft Corporation |
| `windows-implement` | 0.60 | MIT OR Apache-2.0 | Copyright (c) Microsoft Corporation |
| `windows-interface` | 0.59 | MIT OR Apache-2.0 | Copyright (c) Microsoft Corporation |
| `windows-link` | 0.1 | MIT OR Apache-2.0 | Copyright (c) Microsoft Corporation |
| `windows-result` | 0.4 | MIT OR Apache-2.0 | Copyright (c) Microsoft Corporation |
| `windows-strings` | 0.4 | MIT OR Apache-2.0 | Copyright (c) Microsoft Corporation |
| `windows-targets` | 0.53 | MIT OR Apache-2.0 | Copyright (c) Microsoft Corporation |
| `windows_x86_64_msvc` | 0.53 | MIT OR Apache-2.0 | Copyright (c) Microsoft Corporation |
| `serde` | 1 | MIT OR Apache-2.0 | Copyright (c) Erick Tryzelaar, David Tolnay and Serde contributors |
| `serde_derive` | 1 | MIT OR Apache-2.0 | Copyright (c) Erick Tryzelaar, David Tolnay and Serde contributors |
| `serde_json` | 1 | MIT OR Apache-2.0 | Copyright (c) Erick Tryzelaar, David Tolnay and Serde contributors |
| `proc-macro2` | 1 | MIT OR Apache-2.0 | Copyright (c) David Tolnay and contributors |
| `quote` | 1 | MIT OR Apache-2.0 | Copyright (c) David Tolnay and contributors |
| `syn` | 2 | MIT OR Apache-2.0 | Copyright (c) David Tolnay and contributors |
| `itoa` | 1 | MIT OR Apache-2.0 | Copyright (c) David Tolnay and contributors |
| `ryu` | 1 | Apache-2.0 OR BSL-1.0 | Copyright (c) David Tolnay and contributors |
| `memchr` | 2 | Unlicense OR MIT | Copyright (c) Andrew Gallant and contributors |
| `unicode-ident` | 1 | (MIT OR Apache-2.0) AND Unicode-DFS-2016 | Copyright (c) David Tolnay and contributors |

No GPL, LGPL, AGPL, SSPL or other copyleft-licensed crate is linked by RustBar. All
crates above are permissively licensed and are compatible with distribution under MIT.

## License texts

### MIT License (as used by Microsoft `windows*` crates)

```text
MIT License

Copyright (c) Microsoft Corporation.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Apache License 2.0 (alternative license for the crates above)

The Apache-2.0 option is offered by the upstream projects. A copy of the full text is
available at <https://www.apache.org/licenses/LICENSE-2.0>, and `cargo license` prints
the per-crate notice. Where an upstream crate is dual-licensed, RustBar is distributed
under the MIT option, which satisfies the MIT branch of `MIT OR Apache-2.0`.

### Serde, serde_json, proc-macro2, quote, syn, itoa, unicode-ident

```text
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

### ryu (Apache-2.0 OR BSL-1.0)

RustBar uses the Apache-2.0 option. Full text: <https://www.apache.org/licenses/LICENSE-2.0>.
The Boost Software License 1.0 alternative is available in the crate's `LICENSE-BOOST`
file.

### memchr (Unlicense OR MIT)

RustBar uses the MIT option. Full text: <https://opensource.org/license/mit>.

### unicode-ident (Unicode-DFS-2016)

The Unicode data tables used by `unicode-ident` are covered by the Unicode License
Agreement v3 / Unicode DFS 2016: <https://www.unicode.org/license.txt>.

## Verification

The set of crates in a given build is fully determined by the committed `Cargo.lock`. To
reproduce the audit for a checkout:

```powershell
cargo tree --workspace --edges normal
cargo license --all-features --avoid-build-deps --avoid-dev-deps
```

If `Cargo.lock` changes in a pull request, regenerate this file in the same pull request.
