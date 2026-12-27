# messages.cmake: the files that nanopb's generator wrote for the standard device service (gen/nanopb), one list for the computer's build and the ESP-IDF build.
get_filename_component(bench_root "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(bench_messages "${bench_root}/gen/nanopb/google/protobuf/duration.pb.c" "${bench_root}/gen/nanopb/google/rpc/code.pb.c")
foreach(bench_name analog batch claim control device events info pins settings types)
  list(APPEND bench_messages "${bench_root}/gen/nanopb/tpp/firmware/v1/${bench_name}.pb.c")
endforeach()
