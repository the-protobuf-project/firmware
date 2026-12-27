// See commands.pb.h. This one is for the two batch messages.
#pragma once
#include "commands/c/v1/commands.pb.h"
#include "commands/c/v1/device.nb.h"

namespace commands::c::v1 {
using ExecuteBatchRequest = ::commands_c_v1_ExecuteBatchRequest;
using ExecuteBatchResponse = ::commands_c_v1_ExecuteBatchResponse;
}  // namespace commands::c::v1
