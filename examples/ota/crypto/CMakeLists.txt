# The cryptography for a computer: ota_crypto.c, the file that the board uses too, over the Mbed TLS 4 that comes with ESP-IDF 6.1. Nothing is downloaded.
# Needs the target tpp::updates. TPP_IDF_PATH (a -D variable or the environment) is the folder of ESP-IDF. Targets: ota_mbedtls, ota_crypto.
if(NOT TPP_IDF_PATH AND DEFINED ENV{TPP_IDF_PATH})
  set(TPP_IDF_PATH "$ENV{TPP_IDF_PATH}")
endif()
set(ota_psa "${TPP_IDF_PATH}/components/mbedtls/mbedtls/tf-psa-crypto")
if(NOT EXISTS "${ota_psa}/core/psa_crypto.c")
  message(FATAL_ERROR "ota: set TPP_IDF_PATH to an ESP-IDF 6.1, which holds Mbed TLS 4; nothing is at '${ota_psa}'")
endif()
# ESP-IDF's copy of the library includes two headers under names that only ESP-IDF has; on a computer they are the library's own private headers.
foreach(ota_header bignum ecp)
  file(WRITE "${CMAKE_CURRENT_BINARY_DIR}/names/mbedtls/${ota_header}.h" "#define MBEDTLS_DECLARE_PRIVATE_IDENTIFIERS\n#include \"mbedtls/private/${ota_header}.h\"\n")
endforeach()
file(GLOB ota_psa_srcs CONFIGURE_DEPENDS "${ota_psa}/core/*.c" "${ota_psa}/drivers/builtin/src/*.c" "${ota_psa}/platform/*.c")
add_library(ota_mbedtls STATIC ${ota_psa_srcs} "${ota_psa}/utilities/asn1parse.c" "${ota_psa}/utilities/asn1write.c" "${ota_psa}/utilities/constant_time.c" random_host.c)
target_include_directories(ota_mbedtls SYSTEM PUBLIC "${ota_psa}/include" "${ota_psa}/drivers/builtin/include")
target_include_directories(ota_mbedtls PRIVATE "${CMAKE_CURRENT_BINARY_DIR}/names" "${ota_psa}/core" "${ota_psa}/dispatch" "${ota_psa}/drivers/builtin/src" "${ota_psa}/extras"
                           "${ota_psa}/platform" "${ota_psa}/utilities")
target_compile_definitions(ota_mbedtls PUBLIC "TF_PSA_CRYPTO_CONFIG_FILE=\"${CMAKE_CURRENT_SOURCE_DIR}/host_config.h\"")
target_compile_options(ota_mbedtls PRIVATE -w) # the library's own warnings are not ours to fix

add_library(ota_crypto STATIC ota_crypto.c)
target_include_directories(ota_crypto PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}")
target_link_libraries(ota_crypto PUBLIC tpp::updates PRIVATE ota_mbedtls ota_warnings)
