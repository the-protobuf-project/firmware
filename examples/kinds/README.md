# Kinds

The test of the generated command-line client: a service with every kind of call (one answer, a stream of answers, a stream of requests, both) and every type of field. It is
no example of a good service, and no board runs it.

`gen/host/kinds.ctl.cpp` is generated. [`test/device.cpp`](test/device.cpp) is the other end, made by hand on Link, because `fw generate` writes the device side only for calls with one
request and one answer. [`test/e2e.sh`](test/e2e.sh) joins the two with a pair of pseudo-terminals.

`gen/gateway/` is generated too, because `firmware.yaml` says `gateway: true`: a backend calls the same methods with gRPC, streams included. `fw build --gateway` builds it, and
[`test/gateway_e2e.sh`](test/gateway_e2e.sh) tries every kind of call with `grpcurl`; the build adds that test when the gateway and `grpcurl` are there.

```sh
cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp> -DTPP_NANOPB_DIR=<nanopb> [-DTPP_SANITIZE=ON]
cmake --build BUILD && ctest --test-dir BUILD --output-on-failure
```
