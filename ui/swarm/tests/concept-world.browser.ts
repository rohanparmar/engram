import * as THREE from "three";
import { OBB } from "three/addons/math/OBB.js";
import { ConceptWorld } from "../src/concept/world.ts";
import { Sandbox } from "../src/concept/sandbox.ts";

/**
 * Public geometry regression, against concept:dev in a real browser:
 * playwright-cli run-code 'async page => page.evaluate(async () => {
 *   const { checkWorldGeometry } = await import("/tests/concept-world.browser.ts");
 *   return checkWorldGeometry("contact");
 * })'
 * Uses original CAD; never imports a world or opens a backend session.
 */
export async function checkWorldGeometry(
  phase: "stock" | "contact" = "contact",
) {
  const host = document.createElement("div");
  Object.assign(host.style, { width: "1280px", height: "720px" });
  document.body.append(host);
  const world = new ConceptWorld(host);
  const failures: string[] = [];
  const evidence: Record<string, unknown> = {};
  try {
    await world.initialized;
    world.setTime(20);
    const stocked = [...world.parts].map(([name, part]) => ({
      name,
      bounds: new THREE.Box3().setFromObject(part.mesh),
    }));
    for (const { name, bounds } of stocked) {
      if (Math.abs(bounds.min.y) > 0.001)
        failures.push(`${name} is not grounded: ${bounds.min.y.toFixed(4)}`);
    }
    for (let i = 0; i < stocked.length; i++) {
      for (let j = i + 1; j < stocked.length; j++) {
        const a = stocked[i],
          b = stocked[j];
        const intersection = a.bounds.clone().intersect(b.bounds);
        if (!intersection.isEmpty()) {
          const size = intersection.getSize(new THREE.Vector3());
          if (Math.min(size.x, size.y, size.z) > 0.001)
            failures.push(`${a.name} intersects ${b.name}`);
        }
      }
    }
    if (phase === "contact") {
      const contact = (partName: string, worker: string) => {
        const mesh = world.parts.get(partName)!.mesh;
        const bounds = new THREE.Box3().setFromObject(mesh);
        const bottom = bounds.getCenter(new THREE.Vector3());
        bottom.y = bounds.min.y;
        return bottom.distanceTo(
          world.robots.get(worker)!.tool.getWorldPosition(new THREE.Vector3()),
        );
      };
      const contacts: Array<{ time: number; part: string; error: number }> = [];
      for (const [time, part, courier] of [
        [27.4, "solar-01.base", "C1"],
        [77.25, "solar-01.panel", "C1"],
        [113.75, "rack-01.base", "C1"],
        [114.8, "rack-01.base", "C1"],
      ] as const) {
        world.setTime(time);
        const error = contact(part, courier);
        contacts.push({ time, part, error });
        if (error > 0.001)
          failures.push(
            `${part} separates from ${courier} fork by ${error.toFixed(4)} at ${time}s`,
          );
      }
      evidence.contacts = contacts;
      const chassis = (id: string) => {
        const shell = world.robots
          .get(id)!
          .root.children.find(
            (child) => child instanceof THREE.Mesh,
          ) as THREE.Mesh;
        shell.updateWorldMatrix(true, false);
        shell.geometry.computeBoundingBox();
        return new OBB()
          .fromBox3(shell.geometry.boundingBox!)
          .applyMatrix4(shell.matrixWorld);
      };
      for (let time = 78.3; time < 81; time += 0.15) {
        world.setTime(time);
        for (const id of ["A1", "L1"])
          if (chassis("C1").intersectsOBB(chassis(id)))
            failures.push(
              `C1 chassis intersects ${id} during handoff at ${time.toFixed(2)}s`,
            );
      }
      for (const time of [76.1, 76.633, 77, 78.45]) {
        world.setTime(time);
        const courier = world.robots.get("C1")!.root;
        const payload = world.parts.get("solar-01.panel")!.mesh;
        courier.updateMatrixWorld(true);
        payload.updateMatrixWorld(true);
        const inverse = courier.matrixWorld.clone().invert();
        const mast = courier.children.filter(
          (child) => child instanceof THREE.Mesh && child.position.y > 0.7,
        ) as THREE.Mesh[];
        const mastBoxes = mast.map((mesh) => {
          mesh.geometry.computeBoundingBox();
          return mesh.geometry
            .boundingBox!.clone()
            .applyMatrix4(inverse.clone().multiply(mesh.matrixWorld));
        });
        let intersectsMast = false;
        payload.traverse((mesh) => {
          if (!(mesh instanceof THREE.Mesh)) return;
          const vertices = mesh.geometry.getAttribute("position");
          const indices = mesh.geometry.index;
          const transform = inverse.clone().multiply(mesh.matrixWorld);
          for (let i = 0; i < (indices?.count ?? vertices.count); i += 3) {
            const triangle = new THREE.Triangle();
            [triangle.a, triangle.b, triangle.c].forEach((point, corner) =>
              point
                .fromBufferAttribute(
                  vertices,
                  indices ? indices.getX(i + corner) : i + corner,
                )
                .applyMatrix4(transform),
            );
            if (mastBoxes.some((box) => box.intersectsTriangle(triangle)))
              intersectsMast = true;
          }
        });
        if (intersectsMast)
          failures.push(`Forklift mast pierces carried panel at ${time}s`);
      }
      evidence.mastAndHandoffClearance = true;
      world.setTime(81.8);
      if (
        world.robots
          .get("I1")!
          .root.position.distanceTo(new THREE.Vector3(0, 0, -8)) > 0.001
      )
        failures.push("Inspection robot enters a joint-lift work front");
      const relativeCargoRotation = () =>
        world.robots
          .get("C1")!
          .root.quaternion.clone()
          .invert()
          .multiply(world.parts.get("rack-01.base")!.mesh.quaternion);
      world.setTime(113.75);
      const attachedRotation = relativeCargoRotation();
      world.setTime(114.8);
      const rotationError = attachedRotation.angleTo(relativeCargoRotation());
      evidence.carrierRelativeRotationError = rotationError;
      if (rotationError > 0.00001)
        failures.push(
          "Cargo rotates independently from its courier during a curved route",
        );
      world.setTime(79.8);
      const left = world.robots
        .get("A1")!
        .tool.getWorldPosition(new THREE.Vector3());
      const right = world.robots
        .get("L1")!
        .tool.getWorldPosition(new THREE.Vector3());
      evidence.jointGripSpan = left.distanceTo(right);
      if (left.distanceTo(right) < 1)
        failures.push(
          "Joint lift grippers do not contact distinct opposite panel edges",
        );
      world.setTime(81.8);
      const panelBounds = new THREE.Box3().setFromObject(
        world.parts.get("solar-01.panel")!.mesh,
      );
      const panelCenter = panelBounds.getCenter(new THREE.Vector3());
      const edgeTargets = [
        panelCenter.clone().setX(panelBounds.min.x + 0.1),
        panelCenter.clone().setX(panelBounds.max.x - 0.1),
      ];
      const gripErrors = ["A1", "L1"].map((id, i) =>
        world.robots
          .get(id)!
          .tool.getWorldPosition(new THREE.Vector3())
          .distanceTo(edgeTargets[i]),
      );
      evidence.gripErrors = gripErrors;
      if (gripErrors.some((error) => error > 0.035))
        failures.push(
          `Grippers miss the panel surface: ${gripErrors.join(", ")}`,
        );
      const transforms = () =>
        JSON.stringify(
          [...world.parts].map(([name, part]) => [
            name,
            part.mesh.position.toArray(),
            part.mesh.quaternion.toArray(),
          ]),
        );
      const beforeSeek = transforms();
      world.setTime(165);
      world.setTime(81.8);
      if (transforms() !== beforeSeek)
        failures.push("Reverse seeking retains a previous cargo pose");
      const sandbox = new Sandbox();
      sandbox.advance(2);
      const held = sandbox.setRoute("blocked");
      world.setSandbox(held);
      const part = world.parts.get("solar-01.base")!.mesh;
      const courier = world.robots.get("C1")!.root;
      const before = {
        part: part.position.clone(),
        partRotation: part.quaternion.clone(),
        courier: courier.position.clone(),
        courierRotation: courier.quaternion.clone(),
      };
      world.setSandbox(sandbox.setRoute("detour"));
      if (
        before.part.distanceTo(part.position) > 0.00001 ||
        before.courier.distanceTo(courier.position) > 0.00001 ||
        before.partRotation.angleTo(part.quaternion) > 0.00001 ||
        before.courierRotation.angleTo(courier.quaternion) > 0.00001
      )
        failures.push(
          "Selecting a detour changes the held cargo or courier pose before time advances",
        );
      sandbox.setWorkerAvailable("C1", false);
      const frozenPart = part.position.clone();
      const frozenCourier = courier.position.clone();
      world.setSandbox(sandbox.advance(5));
      if (
        part.position.distanceTo(frozenPart) > 0.00001 ||
        courier.position.distanceTo(frozenCourier) > 0.00001
      )
        failures.push("A worker outage moves its reserved payload or courier");
      sandbox.setWorkerAvailable("I1", false);
      world.setSandbox(sandbox.snapshot());
      const parkedInspector = world.robots.get("I1")!.root.position.clone();
      world.setSandbox(sandbox.advance(3));
      if (
        world.robots.get("I1")!.root.position.distanceTo(parkedInspector) >
        0.00001
      )
        failures.push(
          "Offline inspection patrol advances despite frozen support time",
        );
      evidence.detourAndOfflinePosePreserved = true;
    }
    if (failures.length) throw new Error(failures.join("\n"));
    return { phase, stockedParts: stocked.length, evidence, failures };
  } finally {
    await new Promise((resolve) => setTimeout(resolve, 100));
    world.dispose();
    host.remove();
  }
}
