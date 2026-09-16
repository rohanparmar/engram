# Presentation port attribution

The presentation runtime derives from [Isaac Mason's scifi-fetch-quest](https://github.com/isaac-mason/scifi-fetch-quest/tree/187b94b209011b53b9a7fe8ea231b0a95f4a7956), pinned at `187b94b209011b53b9a7fe8ea231b0a95f4a7956`.
Its package.json declares author Isaac Mason and license MIT. The pinned tree has no separate LICENSE file; this is the code license declaration, not an asset-rights clearance. Source checked 2026-09-17.

`src/probes.ts` retains the runtime L2 SH shader and material injection from `src/light-probes.ts`, with bounded atlas validation and one explicit inverse view transform for canonical scene-space lookup. Offline baking, debug probe construction and game dependencies were omitted. The renderer initialization, spectator orbit controls, DPR cap and collider shadow receiver in `src/viewer.ts` adapt the presentation pattern of `src/index.ts`, `src/scene.ts` and `src/shadows.ts`. New local immutable asset verification, canonical snapshot decoding and body geometry binding are Engram code. No quest, character controller, NPC, Crashcat, physics step, stage skip or completion mutation was ported.

The upstream shader states that its SH sampling derives from Three.js r185. The Three.js MIT notice is retained below. Runtime uses exactly Three.js 0.184.0 and Spark 2.1.0. No upstream world, character, texture, collider, navigation or probe asset is included. Private unchanged-reference screenshots and source hashes are recorded in `demo/swarm/assets/reference-smoke.json`; upstream asset rights remain UNKNOWN.

Pinned source SHA256 values:

- `src/light-probes.ts`: `e5ab4a066bd71ffab14402e189116c73f334252608682b14090cfbb0a9f53543`
- `src/shadows.ts`: `08b8c7991318616ec8f99e321f36c7eedf0231a2bc2b145dde95526a2d4d4f45`
- `src/index.ts`: `7d97ae9f16446ddb7820bfbf4276ee0613ca0126ab776fd73e6f17ff9fdd6e4d`
- `src/scene.ts`: `61a3f5a9592c43d585712bed4c792a58fa5822f395389c376178c05b18aae6f9`
- `package.json`: `d04a966995a4aedcaa9eaed042744a69b467481cdf3eefbf400b4cc0eb270ca7`

## Isaac Mason code — declared MIT

Copyright Isaac Mason.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

## Three.js

The MIT License

Copyright © 2010-2026 three.js authors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

## Spark

The MIT License

Copyright © 2025 WORLD LABS TECHNOLOGIES, INC.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
