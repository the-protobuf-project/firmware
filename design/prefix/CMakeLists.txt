# Prefix rule test: real C++ Link runtime at both ends of a memory wire, the real plugin output, five worlds (one device, four tools or hosts). Throwaway.
# Configure from anywhere with an out-of-tree binary dir, so nothing is written into the sources or into the runtime:
#   cmake -S <this folder> -B <build> -DTPP_RUNTIME_CPP=<runtime-cpp> -DTPP_NANOPB_DIR=<nanopb>
# A second build with the sanitizers: add -DTPP_SANITIZE=ON (another binary dir).
cmake_minimum_required(VERSION 3.20)
project(tpp_fw_prefix_sketch LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_C_STANDARD 11)
set(CMAKE_C_EXTENSIONS OFF)

set(TPP_RUNTIME_CPP "${CMAKE_CURRENT_SOURCE_DIR}/../../../runtime-cpp" CACHE PATH "The runtime-cpp checkout (its link folder is added here)")
set(TPP_NANOPB_DIR "" CACHE PATH "The nanopb source tree (pb.h, pb_encode.c, pb_decode.c, pb_common.c)")
option(TPP_SANITIZE "Build everything, Link's libraries included, with -fsanitize=address,undefined" OFF)
if(NOT TPP_NANOPB_DIR OR NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "set -DTPP_NANOPB_DIR=<nanopb checkout>")
endif()
if(TPP_SANITIZE)
  add_compile_options(-fsanitize=address,undefined -fno-sanitize-recover=undefined -fno-omit-frame-pointer)
  add_link_options(-fsanitize=address,undefined)
endif()

# Link's own libraries, built in our binary dir; its tests are not built.
set(TPP_BUILD_TESTS OFF CACHE BOOL "" FORCE)
add_subdirectory("${TPP_RUNTIME_CPP}/link" "${CMAKE_BINARY_DIR}/tpp_link")

set(tpp_flags -Wall -Wextra -Wpedantic -Werror)

# nanopb: its runtime and the C that nanopb wrote. The newer general messages have their own C prefix, so they are a library of their own.
add_library(prefix_nanopb STATIC "${TPP_NANOPB_DIR}/pb_common.c" "${TPP_NANOPB_DIR}/pb_encode.c" "${TPP_NANOPB_DIR}/pb_decode.c"
  gen/nanopb/tpp/general/v1/general.pb.c gen/nanopb/acme/parking/v1/parking.pb.c gen/nanopb/acme/other/v1/other.pb.c)
target_include_directories(prefix_nanopb PUBLIC "${TPP_NANOPB_DIR}" gen/nanopb)
add_library(prefix_nanopb_newer STATIC gen/nanopb_newer/tpp/general/v1/general.pb.c)
target_include_directories(prefix_nanopb_newer PUBLIC "${TPP_NANOPB_DIR}" gen/nanopb_newer)
foreach(lib prefix_nanopb prefix_nanopb_newer)
  target_compile_options(${lib} PRIVATE ${tpp_flags})
endforeach()

# What every world needs: Link's C++ layer, the memory driver, the hand-written codec headers, the tests' own headers.
add_library(prefix_base INTERFACE)
target_include_directories(prefix_base INTERFACE codec test)
target_link_libraries(prefix_base INTERFACE tpp_link_cpp tpp_link_memory tpp_link_os tpp_link)
target_compile_options(prefix_base INTERFACE ${tpp_flags} -fno-exceptions -fno-rtti)

# One object library for each world: it sees only its own generated headers and the nanopb of its own proto.
function(prefix_world name gen nanopb src)
  add_library(${name} OBJECT ${src})
  target_include_directories(${name} PRIVATE "gen/${gen}")
  target_link_libraries(${name} PRIVATE prefix_base ${nanopb})
endfunction()
prefix_world(world_device dev prefix_nanopb test/device.cpp)
prefix_world(world_general tg prefix_nanopb test/tool_general.cpp)
prefix_world(world_newer tn prefix_nanopb_newer test/tool_newer.cpp)
prefix_world(world_diverged to prefix_nanopb test/tool_diverged.cpp)
prefix_world(world_product hp prefix_nanopb test/tool_product.cpp)

add_executable(prefix_test test/main.cpp test/scenarios_test.cpp test/lock_test.cpp)
target_include_directories(prefix_test PRIVATE test)
target_compile_options(prefix_test PRIVATE ${tpp_flags})
target_compile_definitions(prefix_test PRIVATE "PREFIX_DIR=\"${CMAKE_CURRENT_SOURCE_DIR}\"")
target_link_libraries(prefix_test PRIVATE world_device world_general world_newer world_diverged world_product prefix_base prefix_nanopb prefix_nanopb_newer)
enable_testing()
add_test(NAME prefix_test COMMAND prefix_test)
