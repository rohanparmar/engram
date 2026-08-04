# Generated contract reference

The documentation build inspects canonical contract directories and creates two
virtual pages:

- [Protocol contracts](protocol.md) inventories Protobuf packages, messages,
  enums, services, and RPC declarations below `proto/`.
- [API contracts](api.md) inventories files below `api/` plus Protobuf service
  declarations.

Generation occurs in MkDocs' virtual file layer. It does not write into `docs/`,
`proto/`, `api/`, or `gen/`, and it never makes generated prose authoritative.
After M0-004 materializes EMP v1, the same hook will include those files without
hand-maintained navigation changes.
