cmake_minimum_required(VERSION 3.20)
project(ferriton_smt_converter_probe LANGUAGES CXX)
add_library(smt_converter_probe SHARED probe.cpp)
target_compile_features(smt_converter_probe PRIVATE cxx_std_17)
target_include_directories(smt_converter_probe PRIVATE
  "${TRITON_SOURCE}/src/libtriton/includes" "${TRITON_BUILD}/src/libtriton/includes"
  "${CAPSTONE_INCLUDE}" "${Z3_INCLUDE}" "${BITWUZLA_INCLUDE}")
target_link_libraries(smt_converter_probe PRIVATE
  "${TRITON_BUILD}/src/libtriton/Release/triton.lib" "${Z3_LIBRARY}" "${BITWUZLA_LIBRARY}")
