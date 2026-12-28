# The gateway: gRPC on one side, Link on the other (README.md of this folder). Built only with -DLIGHT_GATEWAY=ON, because it needs gRPC for C++, protoc and kiln
# on the computer. Nothing is downloaded. The gRPC code is made from the same proto/ as the firmware, in the build folder.
if(TPP_LINK_SECURITY)
  message(FATAL_ERROR "The gateway has no key, so it cannot reach a light with encryption: set enabled = no in config/encryption.ini, or leave LIGHT_GATEWAY off")
endif()
find_package(Protobuf CONFIG REQUIRED)
find_package(gRPC CONFIG REQUIRED)
find_program(LIGHT_KILN kiln REQUIRED)

set(gw_gen "${CMAKE_CURRENT_BINARY_DIR}/gen")
set(gw_set "${CMAKE_CURRENT_BINARY_DIR}/buildlight.binpb")
set(gw_proto_dir "${CMAKE_CURRENT_SOURCE_DIR}/../proto")
# buildlight.proto and what it imports: annotations that only a compiler reads, but the C++ of protoc includes their headers.
set(gw_protos buildlight/v1/buildlight google/api/annotations google/api/client google/api/field_behavior google/api/http google/api/launch_stage google/api/resource
              buf/validate/validate)
set(gw_sources "${gw_gen}/buildlight/v1/buildlight.grpc.pb.cc")
set(gw_names "")
foreach(p IN LISTS gw_protos)
  list(APPEND gw_sources "${gw_gen}/${p}.pb.cc")
  list(APPEND gw_names "${p}.proto")
endforeach()
add_custom_command(
  OUTPUT ${gw_sources}
  COMMAND ${CMAKE_COMMAND} -E make_directory "${gw_gen}"
  COMMAND ${LIGHT_KILN} "--emit=descriptors=${gw_set}" .
  COMMAND $<TARGET_FILE:protobuf::protoc> "--descriptor_set_in=${gw_set}" "--cpp_out=${gw_gen}" "--grpc_out=${gw_gen}/grpc-all"
          "--plugin=protoc-gen-grpc=$<TARGET_FILE:gRPC::grpc_cpp_plugin>" ${gw_names}
  COMMAND ${CMAKE_COMMAND} -E copy_directory "${gw_gen}/grpc-all" "${gw_gen}"
  DEPENDS "${gw_proto_dir}/buildlight/v1/buildlight.proto"
  WORKING_DIRECTORY "${gw_proto_dir}"
  COMMENT "gRPC code of buildlight.proto"
  VERBATIM)
file(MAKE_DIRECTORY "${gw_gen}/grpc-all")

add_library(buildlight_grpc STATIC ${gw_sources})
target_include_directories(buildlight_grpc SYSTEM PUBLIC "${gw_gen}")
target_link_libraries(buildlight_grpc PUBLIC gRPC::grpc++ gRPC::grpc++_reflection protobuf::libprotobuf)

# The two sides never meet in one source file: both have a class buildlight::v1::Light.
add_library(light_device_link STATIC device_link.cpp)
target_include_directories(light_device_link PRIVATE ../gen/test PUBLIC .)
target_link_libraries(light_device_link PRIVATE buildlight_app tpp_link_serial Threads::Threads buildlight_warnings)
add_executable(light_gateway gateway.cpp)
target_link_libraries(light_gateway PRIVATE light_device_link buildlight_grpc buildlight_warnings)

find_program(LIGHT_GRPCURL grpcurl)
if(LIGHT_GRPCURL)
  foreach(t gateway run)
    add_test(NAME light_${t}_e2e COMMAND sh "${CMAKE_CURRENT_SOURCE_DIR}/${t}_e2e.sh" $<TARGET_FILE:light_gateway> $<TARGET_FILE:buildlight_device> $<TARGET_FILE:pty_wire> "${LIGHT_GRPCURL}")
    set_tests_properties(light_${t}_e2e PROPERTIES TIMEOUT 240)
  endforeach()
else()
  message(STATUS "buildlight: no grpcurl, so the tests of the gateway are not added")
endif()
