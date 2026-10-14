import numpy as np
R = 'D:/ProgramData/ffmpeg_mui/ref/'
N = 80
truth = np.fromfile(R+'truthA_pure.raw', np.uint8).reshape(N,225,400)

def load(name):
    x = np.fromfile(R+name, np.uint8)
    if x.size == N*375*400: return x.reshape(N,375,400)
    if x.size == N*225*400: return x.reshape(N,225,400)
    print('  [warn]', name, x.size); return None

# content signature: mean, std, nonzero count
def sig(fr):
    return (round(float(fr.mean()),2), round(float(fr.std()),2), int(np.count_nonzero(fr > 40)))

tsig = [sig(truth[i]) for i in range(N)]
# content runs
runs = []
i = 0
while i < N:
    j = i
    while j+1 < N and tsig[j+1] == tsig[i]: j += 1
    runs.append((i, j))
    i = j+1
print('=== truth content runs (start-end, sig) ===')
for a,b in runs:
    print(f'  [{a}..{b}] sig={tsig[a]}')

def content_of(fr):
    """return (match_idx or None, label) for a frame"""
    s = sig(fr)
    # exact signature match candidates
    cands = [i for i in range(N) if tsig[i] == s]
    if cands:
        # narrow by exact byte compare
        exact = [i for i in cands if np.array_equal(fr, truth[i])]
        if exact: return exact, 'EXACT'
        return cands, 'SIG'
    # nearest by mean
    best = min(range(N), key=lambda i: abs(tsig[i][0]-s[0]))
    return [best], 'NEAR'

print()
print('=== content sequence mapping ===')
for name, reg in [('asc', None), ('golden_a', slice(0,225)), ('canvas_a', slice(0,225)), ('p1_a', slice(0,225)), ('p2_a', slice(0,225))]:
    fn = {'asc':'f_asc.raw','golden_a':'b0_pure.raw','canvas_a':'c0_pure.raw','p1_a':'g_p1.raw','p2_a':'i_p2.raw'}[name]
    x = load(fn)
    if x is None: continue
    out = []
    for f in range(50, 67):
        fr = x[f] if reg is None else x[f][reg]
        idxs, kind = content_of(fr)
        out.append(f'{f}:[{idxs[0]}..{idxs[-1]}]{kind[:2]}')
    print(f'  {name:9s}: ' + ' '.join(out))
