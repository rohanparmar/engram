# Exact serialized engram.v1.EventEnvelope bytes. The publisher constructs and
# signs the canonical Event; the ROS adapter must not decode and reserialize it.
uint8[<=1048576] event_wire
