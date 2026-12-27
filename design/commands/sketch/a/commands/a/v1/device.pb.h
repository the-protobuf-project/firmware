// The header that Link's generated code includes. nanopb made device.nb.h (C structs);
// Link wants C++ names in commands::a::v1. This glue is hand-written.
#pragma once
#include "commands/a/v1/device.nb.h"
#include "nbcodec.hpp"

namespace commands::a::v1 {
using ExecuteCommandRequest = ::commands_a_v1_ExecuteCommandRequest;
using ExecuteCommandResponse = ::commands_a_v1_ExecuteCommandResponse;
}  // namespace commands::a::v1
