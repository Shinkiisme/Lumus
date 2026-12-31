"""Store the reader's int8 weights as uint8, 128 higher, with the zero point moved along.

The integer results stay the same. But an x86 processor without VNNI adds uint8 x int8 products
in 16 bits and overflows with full-range weights, which made it misread commands.
"""
import sys


def convert(data: bytes) -> bytes:
    import numpy as np
    import onnx
    from onnx import numpy_helper

    model = onnx.load_from_string(data)
    held = {tensor.name: tensor for tensor in model.graph.initializer}
    for node in model.graph.node:
        if node.op_type != "MatMulInteger":
            continue
        for name in (node.input[1], node.input[3]):
            old = numpy_helper.to_array(held[name])
            if old.dtype == np.uint8:  # shared by an earlier node
                continue
            assert old.dtype == np.int8, name
            new = (old.astype(np.int16) + 128).astype(np.uint8)
            held[name].CopyFrom(numpy_helper.from_array(new, name))
    onnx.checker.check_model(model)
    return model.SerializeToString(deterministic=True)


if __name__ == "__main__":
    for path in sys.argv[1:]:
        with open(path, "rb") as file:
            data = convert(file.read())
        with open(path, "wb") as file:
            file.write(data)
