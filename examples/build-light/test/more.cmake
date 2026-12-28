# More tests of the build light, which host/CMakeLists.txt takes in: programs that talk to each other over pseudo-terminals, and the gateway.
# pty_wire (the one of Blink) joins two pseudo-terminals: the real device program is on one, the generated buildlight_ctl on the other.
add_executable(pty_wire "${tpp_root}/../blink/test/pty_wire.c")
target_compile_options(pty_wire PRIVATE -Wall -Wextra -Wpedantic -Werror)

# With encryption on, the same test runs with the key of the device, and a second one tries everything but that key.
set(light_key "")
if(TPP_LINK_SECURITY)
  set(light_key "${tpp_root}/link-key.local")
endif()
add_test(NAME buildlight_e2e COMMAND sh "${CMAKE_CURRENT_LIST_DIR}/e2e.sh" $<TARGET_FILE:buildlight_device> $<TARGET_FILE:buildlight_ctl> $<TARGET_FILE:pty_wire> ${light_key})
set_tests_properties(buildlight_e2e PROPERTIES TIMEOUT 120)
if(TPP_LINK_SECURITY)
  # The same device without encryption, beside the other one: its generated header with the switch off.
  file(READ "${tpp_root}/gen/firmware/buildlight.app.hpp" light_header)
  string(REPLACE "TPP_LINK_SECURITY" "0" light_header "${light_header}")
  file(CONFIGURE OUTPUT "${CMAKE_BINARY_DIR}/plain/buildlight.app.hpp" CONTENT "${light_header}" @ONLY)
  add_executable(buildlight_plain_device "${tpp_root}/gen/firmware/buildlight.main.cpp")
  target_include_directories(buildlight_plain_device BEFORE PRIVATE "${CMAKE_BINARY_DIR}/plain")
  target_link_libraries(buildlight_plain_device PRIVATE buildlight_app tpp::firmware_hw_sim tpp_link_serial buildlight_warnings)
  add_test(NAME buildlight_secure_e2e COMMAND sh "${CMAKE_CURRENT_LIST_DIR}/secure_e2e.sh" $<TARGET_FILE:buildlight_device> $<TARGET_FILE:buildlight_plain_device>
           $<TARGET_FILE:buildlight_ctl> $<TARGET_FILE:pty_wire> "${light_key}")
  set_tests_properties(buildlight_secure_e2e PROPERTIES TIMEOUT 120)
endif()

# The gateway (gateway: true in firmware.yaml) is a Rust program that `fw build --gateway` makes. Its tests run when it and grpcurl are there.
set(light_gateway "${tpp_root}/build/gateway/debug/buildlight_gateway")
find_program(LIGHT_GRPCURL grpcurl)
if(EXISTS "${light_gateway}" AND LIGHT_GRPCURL)
  set(light_programs "${light_gateway}" $<TARGET_FILE:buildlight_device> $<TARGET_FILE:pty_wire> "${LIGHT_GRPCURL}")
  set(light_tests gateway gateway_guard run)
  if(TPP_LINK_SECURITY)
    set(light_tests gateway_guard) # it has no encryption yet: it must say so, and nothing else works
    list(APPEND light_programs secure)
  endif()
  foreach(t IN LISTS light_tests)
    add_test(NAME buildlight_${t}_e2e COMMAND sh "${CMAKE_CURRENT_LIST_DIR}/${t}_e2e.sh" ${light_programs})
    set_tests_properties(buildlight_${t}_e2e PROPERTIES TIMEOUT 240)
  endforeach()
else()
  message(STATUS "buildlight: no build/gateway (fw build --gateway) or no grpcurl, so the tests of the gateway are not added")
endif()
