cmake_minimum_required(VERSION 3.20)
project(ferriton_path_manager_oracle LANGUAGES CXX)

foreach(required TRITON_SOURCE TRITON_BUILD TRITON_CAPSTONE_INCLUDE)
    if(NOT DEFINED ${required})
        message(FATAL_ERROR "Set ${required} to the pinned oracle location.")
    endif()
endforeach()
find_package(Python3 COMPONENTS Interpreter Development.Module REQUIRED)
set(generator "${CMAKE_CURRENT_SOURCE_DIR}/../generate_native.py")
set(generated "${CMAKE_CURRENT_BINARY_DIR}/path_manager.cpp")
execute_process(COMMAND "${Python3_EXECUTABLE}" "${generator}" "${generated}"
    COMMAND_ERROR_IS_FATAL ANY)
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
    "${generator}"
    "${CMAKE_CURRENT_SOURCE_DIR}/../../path-constraint-planning/generate_native.py"
    "${CMAKE_CURRENT_SOURCE_DIR}/../../ast-array-planning/generate_native.py")
Python3_add_library(_path_manager_oracle MODULE "${generated}")
set(fingerprints "")
foreach(source ast/ast.cpp ast/astContext.cpp
        ast/representations/astRepresentation.cpp
        ast/representations/astSmtRepresentation.cpp
        ast/representations/astPythonRepresentation.cpp
        ast/representations/astPcodeRepresentation.cpp
        engines/symbolic/symbolicExpression.cpp
        engines/symbolic/symbolicVariable.cpp
        engines/symbolic/pathConstraint.cpp engines/symbolic/pathManager.cpp
        modes/modes.cpp arch/memoryAccess.cpp arch/bitsVector.cpp arch/instruction.cpp
        includes/triton/ast.hpp includes/triton/astContext.hpp
        includes/triton/symbolicExpression.hpp includes/triton/symbolicVariable.hpp
        includes/triton/memoryAccess.hpp includes/triton/astEnums.hpp
        includes/triton/pathConstraint.hpp includes/triton/pathManager.hpp
        includes/triton/modes.hpp includes/triton/modesEnums.hpp
        includes/triton/instruction.hpp includes/triton/architecture.hpp
        includes/triton/tritonTypes.hpp)
    file(SHA256 "${TRITON_SOURCE}/src/libtriton/${source}" hash)
    string(APPEND fingerprints "${source}=${hash}|")
endforeach()
target_compile_definitions(_path_manager_oracle PRIVATE SOURCE_FINGERPRINTS="${fingerprints}")
target_compile_features(_path_manager_oracle PRIVATE cxx_std_17)
target_include_directories(_path_manager_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}")
target_link_libraries(_path_manager_oracle PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
add_custom_command(TARGET _path_manager_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${TRITON_BUILD}/src/libtriton/Release/triton.dll"
        "$<TARGET_FILE_DIR:_path_manager_oracle>/triton.dll")
