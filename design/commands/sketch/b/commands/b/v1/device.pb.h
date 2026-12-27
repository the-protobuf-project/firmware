// The header that Link's generated code includes. nanopb made device.nb.h (C structs);
// Link wants C++ names in commands::b::v1. This glue is hand-written.
#pragma once
#include "commands/b/v1/device.nb.h"
#include "nbcodec.hpp"

namespace commands::b::v1 {
using ExecuteCommandRequest = ::commands_b_v1_ExecuteCommandRequest;
using ExecuteCommandResponse = ::commands_b_v1_ExecuteCommandResponse;
}  // namespace commands::b::v1
