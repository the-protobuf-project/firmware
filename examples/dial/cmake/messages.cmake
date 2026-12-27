# messages.cmake: the files that nanopb's generator wrote for the project and for the standard device service (gen/nanopb).
get_filename_component(dial_root "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(dial_messages "${dial_root}/gen/nanopb/dial/v1/dial.pb.c" "${dial_root}/gen/nanopb/google/protobuf/duration.pb.c" "${dial_root}/gen/nanopb/google/rpc/code.pb.c")
foreach(dial_name analog batch claim control device events info pins settings types)
  list(APPEND dial_messages "${dial_root}/gen/nanopb/tpp/firmware/v1/${dial_name}.pb.c")
endforeach()
