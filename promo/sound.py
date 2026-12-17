"""Original 120 BPM instrumental and UI cues. No samples or external libraries."""
from array import array
import math
from random import Random
import sys
import wave

rate=48000
frames=rate*30
left=array("f",[0])*frames
right=array("f",[0])*frames
rng=Random(213)
pi=math.pi

def event(at,length,kind,gain,note=55,pan=0):
    start=round(at*rate)
    freq=440*2**((note-69)/12)
    last=0
    for i in range(min(round(rate*length),frames-start)):
        t=i/rate
        phase=2*pi*t*freq
        if kind=="kick":
            v=math.sin(2*pi*(52*t+1.8*(1-math.exp(-45*t))))*math.exp(-12*t)
        elif kind=="bass":
            v=(math.sin(phase)+.23*math.sin(phase*2)+.11*math.sin(phase*3))*math.exp(-4.8*t)
        elif kind=="pluck":
            v=(math.sin(phase+.6*math.sin(phase*2)*math.exp(-13*t))+.2*math.sin(phase*2.002))*math.exp(-7*t)
        elif kind=="swell":
            v=(math.sin(phase)+math.sin(phase*1.002)+.3*math.sin(phase*2))*math.sin(pi*t/length)**2
        else:
            noise=rng.uniform(-1,1)
            v=(noise-last)*.6
            last=noise
            if kind=="hh":v*=math.exp(-67*t)
            if kind=="tap":v=(v+.48*math.sin(phase))*math.exp(-123*t)
            if kind=="snare":v=(v+.4*math.sin(phase))*math.exp(-25*t)
            if kind=="sweep":v*=math.sin(pi*t/length)**4
        v*=gain*min(1,t/.002,(length-t)/.024)
        left[start+i]+=v*(1-pan)
        right[start+i]+=v*(1+pan)

for scene,root in enumerate([38,43,40,45,43,38]):
    offset=scene*5
    chord=[root+24,root+(27 if root in (38,40,45) else 28),root+31,root+38]
    for i,n in enumerate(chord):
        event(offset,4.95,"swell",.032,n,(i-1.5)*.2)
    for beat in range(10):
        at=offset+beat/2
        if scene==5 and beat>7:break
        if beat not in (3,7,9) or scene in [1,4]:event(at,.36,"kick",.5)
        if beat%2==1:event(at,.17,"snare",.23,54)
        for off in (0,.25):event(at+off,.085,"hh",.068 if off else .035,pan=.3 if off else -.2)
        if beat in (0,2,3,5,6,8):event(at+.025,.4,"bass",.27,root+(7 if beat==3 else 0))
    for i,m in enumerate([0,2,3,1,2,3,2,0,1,2]):
        at=offset+i*.5+.125
        if scene==5 and i>6:break
        event(at,.48,"pluck",.135,chord[m],.16*(-1)**i)
        event(at+.185,.45,"pluck",.038,chord[m],-.32*(-1)**i)
    if scene:event(offset-.25,.39,"sweep",.085)
    for k in range(5):
        event(offset+.65+k*.11,.05,"tap",.09,80+k,(-1)**k*.28)
for i,n in enumerate([62,69,74,78]):
    event(28.75+i*.10,.86,"pluck",.145,n)
pcm=array("h")
for i in range(frames):
    amp=28500*min(1,i/(rate*.025),(frames-i)/(rate*.48))
    pcm.extend([int(amp*math.tanh(left[i])),int(amp*math.tanh(right[i]))])
with wave.open(sys.argv[1],"wb") as out:
    out.setparams((2,2,rate,0,"NONE","NONE"))
    out.writeframes(pcm.tobytes())
