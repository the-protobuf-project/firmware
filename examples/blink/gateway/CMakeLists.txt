# The gateway: gRPC on one side, Link on the other (README.md of this folder). Built only with -DBLINK_GATEWAY=ON, because it needs gRPC for C++, protoc and kiln
# on the computer. Nothing is downloaded. The gRPC code is made from the same proto/ as the firmware, in the build folder.
find_package(Protobuf CONFIG REQUIRED)
find_package(gRPC CONFIG REQUIRED)
find_program(BLINK_KILN kiln REQUIRED)

set(gw_gen "${CMAKE_CURRENT_BINARY_DIR}/gen")
set(gw_set "${CMAKE_CURRENT_BINARY_DIR}/blink.binpb")
set(gw_proto_dir "${CMAKE_CURRENT_SOURCE_DIR}/../proto")
# blink.proto and what it imports: annotations that only a compiler reads, but the C++ of protoc includes their headers.
set(gw_protos blink/v1/blink google/api/annotations google/api/client google/api/field_behavior google/api/http google/api/launch_stage google/api/resource
              buf/validate/validate)
set(gw_sources "${gw_gen}/blink/v1/blink.grpc.pb.cc")
set(gw_names "")
foreach(p IN LISTS gw_protos)
  list(APPEND gw_sources "${gw_gen}/${p}.pb.cc")
  list(APPEND gw_names "${p}.proto")
endforeach()
add_custom_command(
  OUTPUT ${gw_sources}
  COMMAND ${CMAKE_COMMAND} -E make_directory "${gw_gen}"
  COMMAND ${BLINK_KILN} "--emit=descriptors=${gw_set}" .
  COMMAND $<TARGET_FILE:protobuf::protoc> "--descriptor_set_in=${gw_set}" "--cpp_out=${gw_gen}" "--grpc_out=${gw_gen}/grpc-all"
          "--plugin=protoc-gen-grpc=$<TARGET_FILE:gRPC::grpc_cpp_plugin>" ${gw_names}
  COMMAND ${CMAKE_COMMAND} -E copy_directory "${gw_gen}/grpc-all" "${gw_gen}"
  DEPENDS "${gw_proto_dir}/blink/v1/blink.proto"
  WORKING_DIRECTORY "${gw_proto_dir}"
  COMMENT "gRPC code of blink.proto"
  VERBATIM)
file(MAKE_DIRECTORY "${gw_gen}/grpc-all")

add_library(blink_grpc STATIC ${gw_sources})
target_include_directories(blink_grpc SYSTEM PUBLIC "${gw_gen}")
target_link_libraries(blink_grpc PUBLIC gRPC::grpc++ gRPC::grpc++_reflection protobuf::libprotobuf)

# The two sides never meet in one source file: both have a class blink::v1::Led.
add_library(blink_device_link STATIC device_link.cpp)
target_include_directories(blink_device_link PRIVATE ../gen/test PUBLIC .)
target_link_libraries(blink_device_link PRIVATE blink_app tpp_link_serial tpp_link_udp Threads::Threads blink_warnings)
add_executable(blink_gateway gateway.cpp)
target_link_libraries(blink_gateway PRIVATE blink_device_link blink_grpc blink_warnings)

# The same App over UDP on this computer.
add_executable(blink_device_udp device_udp.cpp)
target_link_libraries(blink_device_udp PRIVATE blink_app tpp::firmware_hw_sim tpp_link_udp blink_warnings)

find_program(BLINK_GRPCURL grpcurl)
if(BLINK_GRPCURL)
  add_test(NAME blink_gateway_e2e COMMAND sh "${CMAKE_CURRENT_SOURCE_DIR}/e2e.sh" $<TARGET_FILE:blink_gateway> $<TARGET_FILE:blink_device>
           $<TARGET_FILE:blink_device_udp> $<TARGET_FILE:pty_wire> "${BLINK_GRPCURL}")
  set_tests_properties(blink_gateway_e2e PROPERTIES TIMEOUT 120)
  # The same gateway with a table that has a removed method (../test/retired): it must still open the link.
  add_library(blink_device_link_retired STATIC device_link.cpp)
  target_include_directories(blink_device_link_retired PRIVATE ../test/retired ../gen/test PUBLIC .)
  target_link_libraries(blink_device_link_retired PRIVATE blink_app tpp_link_serial tpp_link_udp Threads::Threads blink_warnings)
  add_executable(blink_gateway_retired gateway.cpp)
  target_link_libraries(blink_gateway_retired PRIVATE blink_device_link_retired blink_grpc blink_warnings)
  add_test(NAME blink_gateway_retired_e2e COMMAND sh "${CMAKE_CURRENT_SOURCE_DIR}/e2e.sh" $<TARGET_FILE:blink_gateway_retired> $<TARGET_FILE:blink_device>
           $<TARGET_FILE:blink_device_udp> $<TARGET_FILE:pty_wire> "${BLINK_GRPCURL}")
  set_tests_properties(blink_gateway_retired_e2e PROPERTIES TIMEOUT 120 RUN_SERIAL ON)
else()
  message(STATUS "blink: no grpcurl, so the test of the gateway is not added")
endif()
