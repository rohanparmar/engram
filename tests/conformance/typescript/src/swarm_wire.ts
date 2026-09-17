// Pinned TypeScript binding roundtrip; admission is tested at the API seam.
import { readFileSync } from "node:fs";
import { fromBinary, toBinary, type DescMessage } from "@bufbuild/protobuf";
import {
  WorkerIntentSchema,
  IntentReceiptSchema,
  SkillCommandSchema,
  RobotObservationSchema,
  MissionHistoryEventSchema,
  PresentationSnapshotSchema,
  MissionExecutionEventSchema,
  GatewayFrameSchema,
  MissionContextRequestSchema,
  MissionContextSchema,
  MissionResultRequestSchema,
  MissionResultSchema,
} from "../../../../gen/typescript/engram/demo/v1/swarm_pb.ts";

const schemas: Record<string, DescMessage> = {
  intent: WorkerIntentSchema,
  receipt: IntentReceiptSchema,
  command: SkillCommandSchema,
  observation: RobotObservationSchema,
  history: MissionHistoryEventSchema,
  presentation: PresentationSnapshotSchema,
  execution: MissionExecutionEventSchema,
  gateway: GatewayFrameSchema,
  "context-query": MissionContextRequestSchema,
  context: MissionContextSchema,
  "result-query": MissionResultRequestSchema,
  result: MissionResultSchema,
};
const schema = schemas[process.argv[2] ?? ""];
if (!schema) throw new Error("unsupported message kind");
const bytes = readFileSync(0);
if (bytes.length > 1_048_576) throw new Error("wire too large");
process.stdout.write(toBinary(schema, fromBinary(schema, bytes)));
