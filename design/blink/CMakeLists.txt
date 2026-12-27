# Blink sketch: a C++ device and a C++ host on Link's memory wire, a simulated board, tests. Throwaway: it proves the API can be written as designed.
# Configure from anywhere with an out-of-tree binary dir, so nothing is written into the sources or into the runtime:
#   cmake -S <this folder> -B <build> -DTPP_RUNTIME_CPP=<runtime-cpp>   (the real sibling is ../../../runtime-cpp from this folder)
cmake_minimum_required(VERSION 3.20)
project(tpp_fw_blink_sketch LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_C_STANDARD 11)
set(CMAKE_C_EXTENSIONS OFF)

set(TPP_RUNTIME_CPP "${CMAKE_CURRENT_SOURCE_DIR}/../../../runtime-cpp" CACHE PATH "The runtime-cpp checkout (its link folder is added here)")
set(TPP_NANOPB_DIR "" CACHE PATH "The nanopb source tree (pb.h, pb_encode.c, pb_decode.c, pb_common.c); the runtime of the payload code")
option(TPP_FW_PLAIN "Use plain asserts, not googletest or minigtest" OFF)
if(NOT TPP_NANOPB_DIR OR NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "set -DTPP_NANOPB_DIR=<nanopb checkout> (see README.md)")
endif()

# Link's own libraries, built in our binary dir; its tests are not built.
set(TPP_BUILD_TESTS OFF CACHE BOOL "" FORCE)
add_subdirectory("${TPP_RUNTIME_CPP}/link" "${CMAKE_BINARY_DIR}/tpp_link")

set(tpp_fw_flags -Wall -Wextra -Wpedantic -Werror)

# nanopb: its three sources and the C that nanopb generated for blink.proto (gen/nanopb).
add_library(tpp_fw_nanopb STATIC "${TPP_NANOPB_DIR}/pb_common.c" "${TPP_NANOPB_DIR}/pb_encode.c" "${TPP_NANOPB_DIR}/pb_decode.c" gen/nanopb/blink/v1/blink.pb.c)
target_include_directories(tpp_fw_nanopb PUBLIC "${TPP_NANOPB_DIR}" gen/nanopb)
target_compile_options(tpp_fw_nanopb PRIVATE ${tpp_fw_flags})

# The hardware header hw/tpp/hw.h: the only thing it takes from Link is the error codes (tpp/link/codes.h).
add_library(tpp_hw INTERFACE)
target_include_directories(tpp_hw INTERFACE hw)
target_link_libraries(tpp_hw INTERFACE tpp_link_headers)

# The simulated chip behind tpp/hw.h.
add_library(tpp_fw_sim STATIC sim/sim.cpp)
target_include_directories(tpp_fw_sim PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}")
target_link_libraries(tpp_fw_sim PUBLIC tpp_hw tpp_link_headers)
target_compile_options(tpp_fw_sim PRIVATE ${tpp_fw_flags} -fno-exceptions -fno-rtti)

# What every program here needs: the generated headers of both roles, the hand-written would-generate, the app, the tests' own headers, Link's C++ layer and drivers.
add_library(tpp_fw_blink INTERFACE)
target_include_directories(tpp_fw_blink INTERFACE gen/device gen/host would-generate app test)
target_link_libraries(tpp_fw_blink INTERFACE tpp_fw_sim tpp_fw_nanopb tpp_link_cpp tpp_link_memory tpp_link_os tpp_link)
target_compile_options(tpp_fw_blink INTERFACE ${tpp_fw_flags} -fno-exceptions -fno-rtti)

# The tests: googletest if CMake finds it, else the in-repo minigtest of the runtime, else plain asserts.
find_package(Threads REQUIRED)
find_package(GTest QUIET)
set(tpp_fw_test_libs tpp_fw_blink Threads::Threads)
if(TPP_FW_PLAIN)
  message(STATUS "tests: plain asserts")
  set(tpp_fw_test_defs TPP_FW_PLAIN=1)
elseif(GTest_FOUND)
  message(STATUS "tests: googletest")
  list(APPEND tpp_fw_test_libs GTest::gtest_main)
elseif(EXISTS "${TPP_RUNTIME_CPP}/link/tests/minigtest/gtest_main.cc")
  message(STATUS "tests: googletest not found, using the minigtest of the runtime")
  add_library(tpp_fw_minigtest STATIC "${TPP_RUNTIME_CPP}/link/tests/minigtest/gtest_main.cc")
  target_include_directories(tpp_fw_minigtest PUBLIC "${TPP_RUNTIME_CPP}/link/tests/minigtest")
  list(APPEND tpp_fw_test_libs tpp_fw_minigtest)
else()
  message(STATUS "tests: no googletest, no minigtest: plain asserts")
  set(tpp_fw_test_defs TPP_FW_PLAIN=1)
endif()
enable_testing()
add_executable(blink_test test/blink_test.cpp)
target_link_libraries(blink_test PRIVATE ${tpp_fw_test_libs})
target_compile_definitions(blink_test PRIVATE ${tpp_fw_test_defs})
add_test(NAME blink_test COMMAND blink_test)

# The second application: compile only, no test (see the first lines of the file).
add_library(parking_outline OBJECT test/parking_outline.cpp)
target_link_libraries(parking_outline PRIVATE tpp_fw_blink)
