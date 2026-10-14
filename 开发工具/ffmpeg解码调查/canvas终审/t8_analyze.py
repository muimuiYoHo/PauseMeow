import numpy as np
R = 'D:/ProgramData/ffmpeg_mui/ref/'
N = 80
truth = np.fromfile(R+'truthA_pure.raw', np.uint8).reshape(N,225,400)

def load(name):
    x = np.fromfile(R+name, np.uint8)
    if name in ('b0_pure.raw','c0_pure.raw','g_p1.raw','i_p2.raw') and x.size == N*375*400:
        return x.reshape(N,375,400)
    if name in ('f_asc.raw',) and x.size == N*225*400:
        return x.reshape(N,225,400)
    print('  [warn]', name, 'unexpected size', x.size)
    return None

def rows(series, rng, region=None, label=''):
    out = []
    for f in range(rng[0], rng[1]):
        if f >= len(series): break
        s = series[f] if region is None else series[f][region]
        best, bd = None, 10**9
        for g in range(N):
            d = int((s != truth[g]).sum())
            if d < bd: bd, best = d, g
        out.append(f'{f}->{best}' + ('' if bd==0 else f'(d{bd})'))
    return f'{label}: ' + ' '.join(out)

f_asc = load('f_asc.raw'); b0 = load('b0_pure.raw'); c0 = load('c0_pure.raw')
g_p1 = load('g_p1.raw'); i_p2 = load('i_p2.raw')

print('=== A. asc (pure) vs truth ===')
print('  ', rows(f_asc, (50,67), label='asc'))
print('=== B. golden graph (pure) a-region vs truth ===')
print('  ', rows(b0, (50,67), region=slice(0,225), label='b0a'))
print('=== C. canvas graph (pure) a-region vs truth ===')
print('  ', rows(c0, (50,67), region=slice(0,225), label='c0a'))
print('=== D. canvas graph (pure) b-region vs truth(a-proxy) ===')
print('  ', rows(c0, (50,67), region=slice(225,375), label='c0b'))
print('=== E. p1 (pure, overlay1 out) a-region vs truth ===')
print('  ', rows(g_p1, (50,67), region=slice(0,225), label='p1a'))
print('=== F. i_p2 (pure, overlay2 out) a-region vs truth ===')
print('  ', rows(i_p2, (50,67), region=slice(0,225), label='p2a'))
print()
prod = np.fromfile(R+'cfull375_80.raw', np.uint8).reshape(N,375,400)
t2b = np.fromfile(R+'t2_b.raw', np.uint8).reshape(60,375,400)
print('=== G. PRODUCTION target (default vsync) a-region vs truth ===')
print('  ', rows(prod, (50,67), region=slice(0,225), label='prod'))
print('=== H. t2_b canvas (default vsync) a-region vs truth ===')
print('  ', rows(t2b, (50,60), region=slice(0,225), label='t2b'))
print()
print('=== I. byte-compare pairs (a-region) ===')
def cnt(a, b, rng, reg=slice(0,225)):
    n = 0
    for f in range(rng[0], rng[1]):
        n += int((a[f][reg] != b[f][reg]).sum())
    return n
print('  asc vs truth      :', cnt(f_asc, truth, (0,N), None))
print('  b0  vs truth      :', cnt(b0, truth, (0,N), slice(0,225)))
print('  c0  vs b0         :', cnt(c0, b0, (0,N)))
print('  p1a vs asca       :', cnt(g_p1, f_asc, (0,N), None))
print('  p2a vs p1a        :', cnt(i_p2, g_p1, (0,N), None))
print('  prod vs b0        :', cnt(prod, b0, (0,N)))
print('  t2b vs c0[:60]    :', cnt(t2b, c0, (0,60)))
