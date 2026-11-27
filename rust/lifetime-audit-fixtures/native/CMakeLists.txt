cmake_minimum_required(VERSION 3.20)
project(ferriton_lifetime_audit LANGUAGES CXX)
get_filename_component(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../../.." ABSOLUTE)
set(TRITON_RELEASE "${REPO}/rust/oracle-native/triton-507-build/src/libtriton/Release")
add_library(lifetime_audit_oracle SHARED observe.cpp)
target_compile_features(lifetime_audit_oracle PRIVATE cxx_std_17)
target_include_directories(lifetime_audit_oracle PRIVATE
    "${REPO}/rust/oracle-native/triton-pinned/src/libtriton/includes"
    "${REPO}/rust/oracle-native/triton-507-build/src/libtriton/includes"
    "${REPO}/rust/oracle-native/capstone-507-prefix/include")
target_link_libraries(lifetime_audit_oracle PRIVATE "${TRITON_RELEASE}/triton.lib")
foreach(DLL triton capstone)
  add_custom_command(TARGET lifetime_audit_oracle POST_BUILD
      COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/${DLL}.dll"
      "$<TARGET_FILE_DIR:lifetime_audit_oracle>/${DLL}.dll")
endforeach()
