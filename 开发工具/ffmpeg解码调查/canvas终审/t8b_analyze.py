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

print('=== E. p1 (pure, overlay1 out) a-region vs truth ===')
print('  ', rows(g_p1, (50,67), region=slice(0,225), label='p1a'))
print('=== F. p2 (pure, overlay2 out) a-region vs truth ===')
print('  ', rows(i_p2, (50,67), region=slice(0,225), label='p2a'))
print()
print('=== byte-compare pairs ===')
def cnt(a, b, rng, reg=None):
    n = 0
    for f in range(rng[0], rng[1]):
        n += int((a[f][reg] != b[f][reg]).sum() if reg else (a[f] != b[f]).sum())
    return n
print('  asc vs truth      :', cnt(f_asc, truth, (0,N)))
print('  b0 vs truth       :', cnt(b0, truth, (0,N), slice(0,225)))
print('  c0 vs b0 (full)   :', cnt(c0, b0, (0,N)))
print('  c0 vs b0 (a only) :', cnt(c0, b0, (0,N), slice(0,225)))
print('  c0 vs b0 (b only) :', cnt(c0, b0, (0,N), slice(225,375)))
print('  p1 vs asc         :', cnt(g_p1[:,:225,:], f_asc, (0,N)))
print('  p2 vs p1          :', cnt(i_p2, g_p1, (0,N)))
print('  prod vs b0        :', cnt(np.fromfile(R+'cfull375_80.raw',np.uint8).reshape(N,375,400), b0, (0,N)))
print('  t2b vs c0[:60]    :', cnt(np.fromfile(R+'t2_b.raw',np.uint8).reshape(60,375,400), c0, (0,60)))
print()
print('=== which frames does c0 differ from b0 (list) ===')
d = np.any(c0 != b0, axis=(1,2))
print('  frames:', np.nonzero(d)[0].tolist())
