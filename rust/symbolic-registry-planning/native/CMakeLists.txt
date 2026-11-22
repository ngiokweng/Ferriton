cmake_minimum_required(VERSION 3.20)
project(ferriton_symbolic_registry_oracle LANGUAGES CXX)

foreach(required TRITON_SOURCE TRITON_BUILD TRITON_CAPSTONE_INCLUDE)
    if(NOT DEFINED ${required})
        message(FATAL_ERROR "Set ${required} to the pinned oracle location.")
    endif()
endforeach()
find_package(Python3 COMPONENTS Interpreter Development.Module REQUIRED)
set(generator "${CMAKE_CURRENT_SOURCE_DIR}/../generate_native.py")
set(generated "${CMAKE_CURRENT_BINARY_DIR}/symbolic_registry.cpp")
file(GLOB_RECURSE seam_inputs CONFIGURE_DEPENDS
    "${CMAKE_CURRENT_SOURCE_DIR}/../../*-planning/generate_native.py"
    "${CMAKE_CURRENT_SOURCE_DIR}/../../*-planning/native/*.inc")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
    "${generator}" "${CMAKE_CURRENT_SOURCE_DIR}/registry.inc"
    "${CMAKE_CURRENT_SOURCE_DIR}/../../ast-foundation-planning/native/foundation.cpp"
    ${seam_inputs})
execute_process(COMMAND "${Python3_EXECUTABLE}" "${generator}" "${generated}"
    COMMAND_ERROR_IS_FATAL ANY)
Python3_add_library(_symbolic_registry_oracle MODULE "${generated}")
set(fingerprints "")
foreach(source
        engines/symbolic/symbolicEngine.cpp includes/triton/symbolicEngine.hpp
        engines/symbolic/symbolicSimplification.cpp includes/triton/symbolicSimplification.hpp
        engines/symbolic/symbolicVariable.cpp includes/triton/symbolicVariable.hpp
        engines/symbolic/symbolicExpression.cpp includes/triton/symbolicExpression.hpp
        engines/symbolic/pathManager.cpp includes/triton/pathManager.hpp
        engines/symbolic/pathConstraint.cpp includes/triton/pathConstraint.hpp
        includes/triton/symbolicEnums.hpp includes/triton/tritonTypes.hpp
        ast/ast.cpp ast/astContext.cpp includes/triton/ast.hpp includes/triton/astContext.hpp
        ast/representations/astSmtRepresentation.cpp ast/representations/astPythonRepresentation.cpp
        ast/representations/astPcodeRepresentation.cpp
        arch/architecture.cpp includes/triton/architecture.hpp modes/modes.cpp
        includes/triton/modesEnums.hpp)
    set(path "${TRITON_SOURCE}/src/libtriton/${source}")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${path}")
    file(SHA256 "${path}" hash)
    string(APPEND fingerprints "${source}=${hash}|")
endforeach()
target_compile_definitions(_symbolic_registry_oracle PRIVATE SOURCE_FINGERPRINTS="${fingerprints}")
target_compile_features(_symbolic_registry_oracle PRIVATE cxx_std_17)
target_include_directories(_symbolic_registry_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes" "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}")
target_link_libraries(_symbolic_registry_oracle PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
add_custom_command(TARGET _symbolic_registry_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${TRITON_BUILD}/src/libtriton/Release/triton.dll"
        "$<TARGET_FILE_DIR:_symbolic_registry_oracle>/triton.dll")
