import unittest

try:
    import numpy as np
    from onnx import TensorProto, helper, numpy_helper
except ImportError:
    np = None
from unsigned import convert


@unittest.skipIf(np is None, "needs onnx")
class UnsignedTest(unittest.TestCase):
    def test_same_product(self):
        weight = np.array([[-128, 127], [5, -7]], np.int8)
        zero = np.array([0, 3], np.int8)
        node = helper.make_node("MatMulInteger", ["a", "w", "az", "wz"], ["y"])
        graph = helper.make_graph(
            [node], "g",
            [helper.make_tensor_value_info("a", TensorProto.UINT8, [1, 2]),
             helper.make_tensor_value_info("az", TensorProto.UINT8, [])],
            [helper.make_tensor_value_info("y", TensorProto.INT32, [1, 2])],
            [numpy_helper.from_array(weight, "w"), numpy_helper.from_array(zero, "wz")])
        model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 17)])
        import onnx
        out = {t.name: numpy_helper.to_array(t) for t in
               onnx.load_from_string(convert(model.SerializeToString())).graph.initializer}
        self.assertEqual(out["w"].dtype, np.uint8)
        np.testing.assert_array_equal(
            out["w"].astype(int) - out["wz"], weight.astype(int) - zero)
