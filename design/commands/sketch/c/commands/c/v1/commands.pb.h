// The headers that Link's generated code includes. nanopb made *.nb.h (C structs);
// Link wants C++ names in commands::c::v1. This glue is hand-written.
#pragma once
#include "commands/c/v1/commands.nb.h"
#include "nbcodec.hpp"

namespace commands::c::v1 {
using GetInfoRequest = ::commands_c_v1_GetInfoRequest;
using Info = ::commands_c_v1_Info;
using ReadPinRequest = ::commands_c_v1_ReadPinRequest;
using ReadPinResponse = ::commands_c_v1_ReadPinResponse;
using WritePinRequest = ::commands_c_v1_WritePinRequest;
using WritePinResponse = ::commands_c_v1_WritePinResponse;
using RestartRequest = ::commands_c_v1_RestartRequest;
using RestartResponse = ::commands_c_v1_RestartResponse;
using GetCapabilitiesRequest = ::commands_c_v1_GetCapabilitiesRequest;
using Capabilities = ::commands_c_v1_Capabilities;
}  // namespace commands::c::v1
