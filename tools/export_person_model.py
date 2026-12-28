# Mengubah model TFLite MediaPipe menjadi berkas kecil yang dibaca src/person/net.rs
# Pemakaian: python export_person_model.py model.tflite hasil.bin
import struct, sys
import tflite

raw = open(sys.argv[1], 'rb').read()
model = tflite.Model.GetRootAsModel(raw, 0)
graph = model.Subgraphs(0)
names = {v: k for k, v in vars(tflite.BuiltinOperator).items() if isinstance(v, int)}
shape = lambda i: [int(v) for v in graph.Tensors(int(i)).ShapeAsNumpy()]
constants, slots, steps, outputs = {}, {}, [], []
slot = lambda i: slots.setdefault(int(i), len(slots))
source = int(graph.InputsAsNumpy()[0])
slot(source)

def options(operator, kind):
    result, table = kind(), operator.BuiltinOptions()
    result.Init(table.Bytes, table.Pos)
    return result

def add(kind, *numbers, data=b''):
    steps.append(struct.pack('<B7H', kind, *numbers, *[0] * (7 - len(numbers))) + data)

for i in range(graph.OperatorsLength()):
    operator = graph.Operators(i)
    code = model.OperatorCodes(operator.OpcodeIndex())
    name = names[max(code.BuiltinCode(), code.DeprecatedBuiltinCode())]
    inputs, out = [int(v) for v in operator.InputsAsNumpy()], int(operator.OutputsAsNumpy()[0])
    if name == 'DEQUANTIZE':
        tensor = graph.Tensors(inputs[0])
        constants[out] = (model.Buffers(tensor.Buffer()).DataAsNumpy().tobytes(), shape(inputs[0]))
        continue
    if name == 'RESHAPE':
        outputs.append(slot(inputs[0]))
        continue
    if name == 'CONCATENATION':
        continue
    if name == 'PRELU':
        slope, _ = constants[inputs[1]]
        add(13, slot(inputs[0]), slot(out), shape(out)[3], data=slope)
        continue
    if name in ('CONV_2D', 'DEPTHWISE_CONV_2D', 'CUSTOM'):
        (weights, form), (bias, _) = constants[inputs[1]], constants[inputs[2]]
        stride = 2 if name == 'CUSTOM' else options(operator, tflite.Conv2DOptions if name == 'CONV_2D' else tflite.DepthwiseConv2DOptions).StrideW()
        # Tanpa pinggiran (VALID): seluruh gambar 3x3 menjadi satu titik
        whole = name == 'CONV_2D' and options(operator, tflite.Conv2DOptions).Padding() == 1 and form[1] > 1
        kind = 12 if whole else {'CONV_2D': 0, 'DEPTHWISE_CONV_2D': 1, 'CUSTOM': 8}[name]
        channels = form[3] if name == 'DEPTHWISE_CONV_2D' else form[0]
        add(kind, slot(inputs[0]), slot(out), form[1], form[2], channels, stride, form[3], data=weights + bias)
    elif name == 'AVERAGE_POOL_2D':
        # Hanya rata-rata seluruh gambar yang didukung
        assert shape(out)[1:3] == [1, 1], shape(out)
        add(7, slot(inputs[0]), slot(out))
    elif name in ('ADD', 'MUL'):
        add(2 if name == 'ADD' else 3, slot(inputs[0]), slot(out), slot(inputs[1]))
    elif name in ('RELU', 'HARD_SWISH', 'LOGISTIC', 'MEAN', 'MAX_POOL_2D'):
        add({'RELU': 4, 'HARD_SWISH': 5, 'LOGISTIC': 6, 'MEAN': 7, 'MAX_POOL_2D': 11}[name], slot(inputs[0]), slot(out))
    elif name == 'RESIZE_BILINEAR':
        add(9, slot(inputs[0]), slot(out), *shape(out)[1:3])
    elif name == 'PAD':
        add(10, slot(inputs[0]), slot(out), shape(out)[3])
    else:
        raise SystemExit('belum didukung: ' + name)
if not outputs:
    outputs.extend(slot(v) for v in graph.OutputsAsNumpy())
height, width = shape(source)[1:3]
header = struct.pack('<4s5H', b'UTK2', len(slots), len(steps), height, width, len(outputs)) + struct.pack(f'<{len(outputs)}H', *outputs)
open(sys.argv[2], 'wb').write(header + b''.join(steps))
print(len(slots), 'data,', len(steps), 'langkah, hasil', outputs)
