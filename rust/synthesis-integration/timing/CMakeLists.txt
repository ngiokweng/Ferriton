cmake_minimum_required(VERSION 3.20)
project(ferriton_synthesis_timing LANGUAGES CXX)
add_executable(synthesis_timing native.cpp)
target_compile_features(synthesis_timing PRIVATE cxx_std_17)
target_include_directories(synthesis_timing PRIVATE
  "${TRITON_SOURCE}/src/libtriton/includes"
  "${TRITON_BUILD}/src/libtriton/includes"
  "${CAPSTONE_INCLUDE}" "${Z3_INCLUDE}" "${BITWUZLA_INCLUDE}")
target_link_libraries(synthesis_timing PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
