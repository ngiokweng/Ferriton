cmake_minimum_required(VERSION 3.20)
project(ferriton_ir_nop_oracle LANGUAGES CXX)
get_filename_component(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../../.." ABSOLUTE)
set(TRITON_SOURCE "${REPO}/rust/oracle-native/triton-pinned")
set(TRITON_RELEASE "${REPO}/rust/oracle-native/triton-507-build/src/libtriton/Release")
add_library(ir_nop_oracle SHARED observe.cpp)
target_compile_features(ir_nop_oracle PRIVATE cxx_std_17)
target_compile_options(ir_nop_oracle PRIVATE /utf-8)
target_include_directories(ir_nop_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${REPO}/rust/oracle-native/triton-507-build/src/libtriton/includes"
    "${REPO}/rust/oracle-native/capstone-507-prefix/include")
target_link_libraries(ir_nop_oracle PRIVATE "${TRITON_RELEASE}/triton.lib")
foreach(DEPENDENCY triton capstone)
  add_custom_command(TARGET ir_nop_oracle POST_BUILD
      COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/${DEPENDENCY}.dll"
          "$<TARGET_FILE_DIR:ir_nop_oracle>/${DEPENDENCY}.dll")
endforeach()
