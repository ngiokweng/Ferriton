cmake_minimum_required(VERSION 3.20)
project(ferriton_llvm_probe LANGUAGES CXX)
add_executable(llvm_probe probe.cpp)
set_property(TARGET llvm_probe PROPERTY MSVC_RUNTIME_LIBRARY MultiThreaded)
target_compile_features(llvm_probe PRIVATE cxx_std_17)
target_include_directories(llvm_probe PRIVATE
  "${TRITON_SOURCE}/src/libtriton/includes"
  "${TRITON_BUILD}/src/libtriton/includes"
  "${LLVM_SDK}/include" "${CAPSTONE_INCLUDE}" "${Z3_INCLUDE}" "${BITWUZLA_INCLUDE}")
target_link_libraries(llvm_probe PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib" ${LLVM_LIBS})
