import sess, sys
cases = [("koeo_maf_123",[(6,123)]),("koeo_maf_40",[(6,40)]),("koeo_maf_20",[(6,20)]),("koeo_tp_512",[(7,512)]),("koeo_tp_100",[(7,100)]),("koeo_tp_250",[(7,250)]),("koeo_nds_512",[(10,512)]),("koeo_evp_512",[(12,512)]),("koeo_evp_200",[(12,200)]),("koeo_ect_300",[(8,300)]),("koeo_act_300",[(9,300)])]
for name, ads in cases:
    pre=[{"cmd":"set_ad","channel":c,"counts":v} for c,v in ads]
    r=sess.routine(name,"bench",builtin="koeo",pre=pre)
    for x in r:
        if x['cmd']=='codes': print(name,[b['codes'] for b in x['blocks'] if b['class']=='fast'][:1])
        elif not x.get('ok'): print(name, x)
