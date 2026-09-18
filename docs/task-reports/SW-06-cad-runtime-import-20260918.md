# SW-06 runtime CAD import boundary

Bounded demo integration fix under the user-assigned completion objective.
SW-04/SW-06 and source-v1/ASTRA_AND_CAD.md permit runtime use of prepared CAD
material; imported value types must not eagerly rebuild/load the geometry tools.
No generated binding, geometry, policy, command or authority changes.

The combined actual native/owned-Postgres check on clean fca82fe1 and368fe5fd
timed out during Initialize before dispatch. A native process sample and a
separate same-configuration faulthandler probe traced this to
registered_profile → composition → batteries → cad.types → cad.__init__ →
Design → CadQuery/OCP/VTK dynamic library loading. The30-second Initialize and
all existing startup/physics bounds remain unchanged.

The public package now resolves Design only when requested; all value exports
remain directly available. The regression imports public runtime value types
in a fresh process where geometry tooling is unavailable: observed RED then
GREEN. Existing real Design inventory/mass-property qualification passes for
all28 parts; the first invocation used a nonexistent class and is retained as
a setup failure. The unchanged actual native/owned-DB case passes in16.378
wrapper seconds after the import fix. These are development results; clean
qualification/root gates and independent review are recorded separately.

This does not complete SW-06, SW-30 or canonical LIVE acceptance.

Clean52b0f8ec qualification passes: actual native/owned-Postgres14.574s;
two CAD import/inventory cases2.296s; two native frozen retry/durability cases
3.663s; root lint79.812s. All2,986 source paths match before/after and exactGit.
Root fmt on the same production delta passed7.047s before source commit.
Ten lossless pairs are retained in recovery-integration-fixed/receipt.json.
Full root test remains running on earlier frozenf857f296; final-revision full
regression and full-demo acceptance are not claimed.
