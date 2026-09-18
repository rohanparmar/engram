/** Authored film time; these events do not authorize physical execution. */
export const progress = (time: number, start: number, end: number): number =>
  Math.max(0, Math.min(1, (time - start) / (end - start)));
export const smooth = (x: number): number => x * x * (3 - 2 * x);
export const mix = (a: number, b: number, p: number): number => a + (b - a) * p;
export type Position = [number, number, number];

export const CORRIDOR_BUILD_CUTS = [59.3, 60.4] as const;

export const BATTERY_SERVICE = {
  unlatch: [65, 65.3],
  extract: [65.35, 65.75],
  turnOut: [65.75, 66.05],
  store: [66.05, 66.95],
  withdraw: [66.95, 67.05],
  raiseEmpty: [67.05, 67.15],
  cross: [67.15, 68.8],
  lowerEmpty: [68.8, 68.9],
  approach: [68.9, 69],
  retrieve: [69, 69.9],
  turnIn: [69.9, 70.2],
  insert: [70.2, 70.6],
  latch: [70.6, 70.9],
  depart: [71, 72],
} as const;

/** A readable central set-out segment of the authored hall's actual front edge. */
export function hallFrontSetout(hall: {
  center_m: Position;
  size_m: Position;
}): [number, number][] {
  const half = Math.min(3, hall.size_m[0] / 2),
    z = hall.center_m[2] + hall.size_m[2] / 2;
  return [
    [hall.center_m[0] - half, z],
    [hall.center_m[0] + half, z],
  ];
}

/** Each continuous shot holds one piece; omitted work occurs at editorial cuts. */
export function corridorConstructionState(time: number, pieceCount: number) {
  if (!Number.isFinite(time) || !Number.isInteger(pieceCount) || pieceCount < 2)
    throw new RangeError("Invalid corridor construction time or piece count");
  if (time < 57) return { progress: 0, shot: "waiting" as const };
  if (time < CORRIDOR_BUILD_CUTS[0])
    return {
      progress: progress(time, 57, CORRIDOR_BUILD_CUTS[0]) / pieceCount,
      shot: "first-placement" as const,
    };
  if (time < CORRIDOR_BUILD_CUTS[1])
    return {
      progress:
        (Math.floor(pieceCount / 2) +
          progress(time, CORRIDOR_BUILD_CUTS[0], CORRIDOR_BUILD_CUTS[1])) /
        pieceCount,
      shot: "later-placement" as const,
    };
  return { progress: 1, shot: "complete" as const };
}

export function componentState(t: number) {
  const approach = smooth(progress(t, 23, 28));
  const height =
    t < 31
      ? 0.87
      : t < 34
        ? mix(0.87, 2.85, smooth(progress(t, 31, 34)))
        : mix(2.85, 2.49, smooth(progress(t, 35, 35.8)));
  const z =
    t < 31
      ? mix(78.78, 68.5, approach)
      : mix(68.5, 66.5, smooth(progress(t, 33, 35)));
  const supports =
    t < 30.8
      ? ["hero-carrier-a"]
      : t < 31
        ? ["hero-carrier-a", "hero-lift-a", "hero-lift-b"]
        : t < 35.8
          ? ["hero-lift-a", "hero-lift-b"]
          : t < 36.5
            ? ["hero-lift-a", "hero-lift-b", "assembly-jig"]
            : ["assembly-jig"];
  return {
    id: "structural-module-hero-01",
    position: [-48, height, z] as Position,
    supports,
  };
}

export function batteryState(t: number) {
  const used: { id: string; position: Position; support: string } = {
    id: "battery-used-01",
    position: [-110, 0.43, 128.85],
    support: "hero-carrier-a",
  };
  const spare: typeof used = {
    id: "battery-spare-02",
    position: [-108.8, 0.43, 129.2],
    support: "charging-slot-02",
  };
  if (t >= BATTERY_SERVICE.extract[0]) {
    used.support =
      t < BATTERY_SERVICE.store[1] ? "service-fork" : "charging-slot-01";
    used.position = [
      mix(-110, -111.2, smooth(progress(t, ...BATTERY_SERVICE.store))),
      0.43 +
        0.29 *
          (smooth(progress(t, ...BATTERY_SERVICE.turnOut)) -
            smooth(progress(t, 66.8, BATTERY_SERVICE.store[1]))),
      mix(128.85, 129.2, smooth(progress(t, ...BATTERY_SERVICE.extract))),
    ];
  }
  if (t >= BATTERY_SERVICE.retrieve[0]) {
    spare.support =
      t < BATTERY_SERVICE.insert[1] ? "service-fork" : "hero-carrier-a";
    spare.position = [
      mix(-108.8, -110, smooth(progress(t, ...BATTERY_SERVICE.retrieve))),
      0.43 +
        0.29 *
          (smooth(progress(t, BATTERY_SERVICE.retrieve[0], 69.15)) -
            smooth(progress(t, ...BATTERY_SERVICE.turnIn))),
      mix(129.2, 128.85, smooth(progress(t, ...BATTERY_SERVICE.insert))),
    ];
  }
  return { used, spare };
}

/** Battery service pose and tool target share the same authored custody path. */
export function batteryServiceState(t: number) {
  const { used, spare } = batteryState(t);
  const target =
    t < BATTERY_SERVICE.store[1]
      ? used.position
      : t < BATTERY_SERVICE.retrieve[0]
        ? ([
            mix(
              used.position[0],
              spare.position[0],
              smooth(progress(t, ...BATTERY_SERVICE.cross)),
            ),
            0.43 +
              0.29 *
                (smooth(progress(t, ...BATTERY_SERVICE.raiseEmpty)) -
                  smooth(progress(t, ...BATTERY_SERVICE.lowerEmpty))),
            129.2 +
              0.26 *
                (smooth(progress(t, ...BATTERY_SERVICE.withdraw)) -
                  smooth(progress(t, ...BATTERY_SERVICE.approach))),
          ] as Position)
        : spare.position;
  return {
    target,
    // Empty forks retract with the arm; the base remains in its clear travel lane.
    position: [
      target[0],
      0,
      (t >= BATTERY_SERVICE.store[1] && t < BATTERY_SERVICE.retrieve[0]
        ? 129.2
        : target[2]) + 0.82,
    ] as Position,
    // Fixed wheels: finish extraction, pivot while stopped, then drive along X.
    yaw:
      Math.PI +
      (Math.PI / 2) *
        (smooth(progress(t, ...BATTERY_SERVICE.turnOut)) -
          smooth(progress(t, ...BATTERY_SERVICE.turnIn))),
    travel:
      -0.35 * smooth(progress(t, ...BATTERY_SERVICE.extract)) +
      1.2 * smooth(progress(t, ...BATTERY_SERVICE.store)) -
      2.4 * smooth(progress(t, ...BATTERY_SERVICE.cross)) +
      1.2 * smooth(progress(t, ...BATTERY_SERVICE.retrieve)) +
      0.35 * smooth(progress(t, ...BATTERY_SERVICE.insert)),
  };
}

/** Supported transfer, then a clear withdrawal before the original turns to service. */
export function serviceTransferState(t: number) {
  const turn = smooth(progress(t, 63.7, 64.15));
  const original = {
    position: [
      mix(-108, -110, turn),
      0,
      t < 63.25
        ? mix(116, 120.78, smooth(progress(t, 61, 63)))
        : t < 64.15
          ? mix(120.78, 118.9, smooth(progress(t, 63.25, 63.7)))
          : t < BATTERY_SERVICE.depart[0]
            ? mix(118.9, 128, smooth(progress(t, 64.15, 65)))
            : mix(128, 126.5, smooth(progress(t, ...BATTERY_SERVICE.depart))),
    ] as Position,
    yaw: Math.PI * turn,
  };
  const replacement = {
    position: [
      -107.9,
      0,
      t < 63.5
        ? mix(126, 123.22, smooth(progress(t, 61.8, 63.5)))
        : mix(123.22, 116, smooth(progress(t, 64, 65.5))),
    ] as Position,
    yaw: Math.PI,
  };
  return {
    original,
    replacement,
    load: {
      id: "service-component-02",
      position: [
        -108,
        0.86,
        t < 63
          ? original.position[2] + 1.22
          : t < 64
            ? 122
            : replacement.position[2] - 1.22,
      ] as Position,
      supports:
        t < 63
          ? ["hero-carrier-a"]
          : t < 63.25
            ? ["hero-carrier-a", "transfer-jig"]
            : t < 63.5
              ? ["transfer-jig"]
              : t < 64
                ? ["transfer-jig", "hero-carrier-b"]
                : ["hero-carrier-b"],
    },
  };
}

export function factoryState(time: number) {
  if (!Number.isFinite(time)) throw new RangeError("Film time must be finite");
  const t = Math.max(0, Math.min(90, time));
  return {
    time: t,
    footingId: "footing-existing-01",
    corridorRevision: t < 53 ? "V1" : "V2",
    revisedMarked: progress(t, 53, 57),
    hallProgress:
      t < 19
        ? 0
        : t < 72
          ? 0.08 + progress(t, 19, 72) * 0.55
          : 0.63 + progress(t, 72, 83) * 0.37,
  };
}
