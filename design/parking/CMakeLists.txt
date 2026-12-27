# Parking sensor sketch: a C++ device and a C++ host on Link's memory wire, a simulated distance part, a clock that the test owns. Throwaway: it proves that the
# application can be written as designed. Configure from anywhere with an out-of-tree binary dir, so nothing is written into the sources or into the runtime:
#   cmake -S <this folder> -B <build> -DTPP_RUNTIME_CPP=<runtime-cpp> -DTPP_NANOPB_DIR=<nanopb checkout>
#   (the real sibling of runtime-cpp is ../../../runtime-cpp from this folder; -DTPP_SANITIZE=ON adds -fsanitize=address,undefined to every target)
cmake_minimum_required(VERSION 3.20)
project(tpp_fw_parking_sketch LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_C_STANDARD 11)
set(CMAKE_C_EXTENSIONS OFF)

set(TPP_RUNTIME_CPP "${CMAKE_CURRENT_SOURCE_DIR}/../../../runtime-cpp" CACHE PATH "The runtime-cpp checkout (its link folder is added here)")
set(TPP_NANOPB_DIR "" CACHE PATH "The nanopb source tree (pb.h, pb_encode.c, pb_decode.c, pb_common.c); the runtime of the payload code")
set(TPP_BLINK_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../blink" CACHE PATH "The blink sketch, read only: its fw/ (runner, parts, the distance part) and hw/ are reused")
option(TPP_SANITIZE "Build everything with -fsanitize=address,undefined" OFF)
if(NOT TPP_NANOPB_DIR OR NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "set -DTPP_NANOPB_DIR=<nanopb checkout> (see README.md)")
endif()
if(TPP_SANITIZE)  # before the subdirectories, so that Link's libraries and nanopb get it too
  add_compile_options(-fsanitize=address,undefined -fno-sanitize-recover=undefined -fno-omit-frame-pointer)
  add_link_options(-fsanitize=address,undefined)
endif()

# Link's own libraries and its nanopb adapter, built in our binary dir; its tests are not built.
set(TPP_BUILD_TESTS OFF CACHE BOOL "" FORCE)
add_subdirectory("${TPP_RUNTIME_CPP}/link" "${CMAKE_BINARY_DIR}/tpp_link")
if(NOT TARGET tpp::link_nanopb)
  message(FATAL_ERROR "the nanopb adapter of runtime-cpp was not built: is TPP_NANOPB_DIR a nanopb 0.4 folder?")
endif()

set(tpp_fw_flags -Wall -Wextra -Wpedantic -Werror)
set(tpp_fw_cxx_flags ${tpp_fw_flags} -fno-exceptions -fno-rtti)

# The C structs that nanopb wrote (gen/nanopb), all of them: the descriptor of ExecuteCommandRequest names every message of the standard service.
file(GLOB_RECURSE tpp_fw_pb_sources CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/gen/nanopb/*.pb.c")
add_library(tpp_fw_parking_pb STATIC ${tpp_fw_pb_sources})
target_include_directories(tpp_fw_parking_pb PUBLIC gen/nanopb)
target_link_libraries(tpp_fw_parking_pb PUBLIC tpp::link_nanopb)
target_compile_options(tpp_fw_parking_pb PRIVATE ${tpp_fw_flags})

# What the program needs: the generated headers of both roles, would-generate, the owner's app, the new fw/ and sim/ of this folder, and from the blink sketch the
# runner, the parts and the hw header (read only). The runtime root is for the drivers (link/drivers/...). Flags: C++20 (above), -Wall -Wextra -Wpedantic -Werror, no exceptions, no RTTI.
add_library(tpp_fw_parking INTERFACE)
target_include_directories(tpp_fw_parking INTERFACE gen/device gen/host would-generate app test . "${TPP_BLINK_DIR}" "${TPP_BLINK_DIR}/hw" "${TPP_RUNTIME_CPP}")
target_link_libraries(tpp_fw_parking INTERFACE tpp_fw_parking_pb tpp_link_cpp tpp_link_memory tpp_link_os tpp_link)
target_compile_options(tpp_fw_parking INTERFACE ${tpp_fw_cxx_flags})

# The tests (one program, twelve files): googletest if CMake finds it, else the minigtest of the runtime, else plain asserts (-DTPP_FW_PLAIN=ON asks for them).
option(TPP_FW_PLAIN "Use plain asserts, not googletest or minigtest" OFF)
find_package(Threads REQUIRED)
find_package(GTest QUIET)
set(tpp_fw_test_libs tpp_fw_parking Threads::Threads)
set(tpp_fw_test_defs "")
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
add_executable(parking_test test/reports_test.cpp test/decide_test.cpp test/settings_test.cpp test/fault_test.cpp test/sleep_beat_test.cpp test/sleep_state_test.cpp test/sleep_block_test.cpp test/sleep_same_test.cpp test/retained_test.cpp test/sleep_link_test.cpp test/sleep_setting_test.cpp test/runner_link_test.cpp)
target_link_libraries(parking_test PRIVATE ${tpp_fw_test_libs})
target_compile_definitions(parking_test PRIVATE ${tpp_fw_test_defs})
add_test(NAME parking_test COMMAND parking_test)
