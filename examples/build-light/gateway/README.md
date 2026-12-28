# The gateway of the build light

`light_gateway` lets a backend report a build, or choose a colour, with gRPC. It serves the `BuildLight` service of [`buildlight.proto`](../proto/buildlight/v1/buildlight.proto) and answers each call by making the
same call to the board over Link.

```sh
build/host/gateway/light_gateway LISTEN_PORT SERIAL_PORT      # for example: 50051 and the board's port; LISTEN_PORT 0 takes a free one and prints it
```

> **For one computer.** It listens on `127.0.0.1` and has no option for another address: there is no TLS and no sign-in. Every program on this computer can call it.

It starts without the board, and it stays when the board is unplugged. Twice a second it looks whether the port still names the same device, and opens it again when it does not:
a serial line that is gone reads as silence, so reading alone would never tell. Every 2 s it asks the board whether it is there. A port with no session for 15 s is
closed and opened again. It says on stderr when the light comes and goes.

The board must speak over USB and without encryption: `enabled = no` in `../config/bluetooth.ini` (committed as `yes`) and in `../config/encryption.ini`.

It does not keep the last report or colour: after the board was away the light is dark until the next one.

## Files

| File | What it is |
| --- | --- |
| `gateway.cpp` | the gRPC side: the service, the checks of a request, the status codes, `main` |
| `device_link.hpp`, `device_link.cpp` | the Link side: the port, the thread that keeps the link open |
| `gateway_e2e.sh`, `run_e2e.sh`, `rig.sh` | the tests with `grpcurl`, the gateway, the device program and `light-run`, on pseudo-terminals |

The two sides are separate files because nanopb and protobuf both make a `buildlight::v1::Light`.

## Errors

| The backend gets | When |
| --- | --- |
| `INVALID_ARGUMENT` | the name is not `light`, the phase is missing or unknown, the build has more than 32 bytes or a zero byte, or the colour is missing or has a number out of range |
| `UNAVAILABLE` | no session with the board within 3 s, or it was unplugged during the call |
| `DEADLINE_EXCEEDED` | the board took the call and did not answer in time |
| any other code | what the board answered, unchanged |
