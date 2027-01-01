# O3: a raw step can move the meter and filter without moving selected air.
def check($ok;$why): if $ok then . else error($why) end;
def near($x;$y;$tol): (($x-$y)|fabs)<$tol;
def kg($x): $x*0.45359237/4194304;
def radians($x): $x*3.141592653589793/180;
def approach($x;$t;$gain):
  (($x-$t)|fabs) as $gap |
  if $gap<=1 then $x else
    ([1,($gap*$gain/65536|floor)]|max) as $step |
    if $x<$t then $x+$step else $x-$step end
  end;
def filter($events;$n):
  ($events|map(select(.[0]|length==1))) as [$a,$b,$c,$d,$p] |
  $a as [$_,$at,$base,$input,$hist,$older,$prev,$cap,$gain] |
  ([0,2*$input-$hist]|max) as $positive | ([$positive,65535]|min) as $target |
  approach($base;$target;$gain) as $first | approach($first;$target;$gain) as $second |
  (if $base>$cap then ["base",$base]
   elif $second<$prev and $hist>$older then ["previous",$prev]
   elif $second>$cap then ["cap",$cap] else ["filtered",$second] end) as $arm |
  (if $p[6]>=128 then ["crank",$p[5]]
   elif ($p[7]%2)==1 then ["alternate",$p[4]] else ["normal",$p[3]] end) as $selected |
  # 0302 is already loaded before the normal-candidate branches.
  # Likewise 075C is loaded before the final overrides.
  (["a","b","c"] + (if $arm[0]=="base" then [] else [$arm[0]] end) +
   ["d"] + (if $selected[0]=="crank" then [] else [$selected[0]] end) + ["p"]) as $path |
  check(($events|map(.[0]))==$path and
        ($events|map(.[1]))==($events|map(.[1])|unique) and
        $b[2]==$target and $b[3]==$first and $c[2]==$second and $d[2]==$second and
        $d[3]==$arm[1] and $p[3]==$arm[1] and $p[2]==$selected[1];"filter/selector at \($n)") |
  {start:$at,store:$p[1],base:$base,input:$input,prev:$prev,target:$target,first:$first,second:$second,
   path:$arm[0],normal:$arm[1],source:$selected[0],raw:$selected[1]};
. as $all |
check(length>0 and all(.[];.ok==true and (.illegal//0)==0 and (.watchdog_resets//0)==0 and
      (.rejected//0)==0);"bench or charge rejection") |
check(.[0].cmd=="load" and .[0].size==221184 and .[0].identity.calibration=="968d52029ac206e0"
      and .[0].states_per_second==9000000 and .[0].edits==0 and .[0].bank_map==[0,1,9,8]
      and .[0].short_bank==1 and .[0].ledger_state=="none";"expected original R6 without sidecar") |
[range(length)|select($all[.].cmd=="charge")] as $ix |
[range(length)|select($all[.].cmd=="set_ext")] as $steps |
check(($ix|length)==64 and $steps==[4,$ix[7]+7] and all($steps[];$all[.].applied) and
      $all[4].seen==24576 and $all[$steps[1]].seen==$adc and length==$ix[-1]+8 and
      .[-1].cmd=="debug_log" and .[-1].dropped==0 and .[-1].count==(.[-1].lines|length);
      "incomplete run or unexpected input step") |
(reduce (.[-1].lines[]|.text|split(" ")|.[0:1]+(.[1:]|map(tonumber))) as $event
  ([]; if $event[0]=="a" then .+[[$event]] else .[-1]+=[$event] end)) as $log |
check(($log|length)==64;"missing filter entry") |
(if $rpm==1200 then 5 else 2 end) as $seed |
$all[$ix[$seed-1]].fill as $first |
(0.5*(radians($first.rpm*6)|. * .)) as $initial |
[range(64) as $i | ($i+1) as $n | $ix[$i] as $k | $all[$k-1:$k+7] as $r |
 $r[1] as $c | $c.fill as $f | $c.engine as $e | $c.shaft as $s | $r[2] as $pins |
 $s.sector as $sector |
 filter($log[$i];$n) as $a |
 (if $a.source=="normal" then "0:0x50AB" elif $a.source=="alternate" then "8:0x397E" else "8:0x33B5" end) as $site |
 check(($f|has("source_states")) and $f.source_writer==$site and $f.source_age_now_states==$f.source_age_states and
   $f.source_states+$f.source_age_states==$f.states and $f.source_states<$a.store and
   ($a.source!="crank" or $f.source_states==209724);
    "source timing at \($n)") |
 $c.saved_copy as $copy |
 ([$ix[0:$i][]|$all[.].fill|select(.states<=$copy.read_states)]|last) as $prior |
 check($copy.read_states<$copy.states and $copy.states<$f.states and
       $copy.fill_states==$prior.states and $copy.source_states==$prior.source_states and
       $copy.source_writer==$prior.source_writer and $copy.raw==($prior.raw//2097);
       "background read or copy at \($n)") |
 check($r[0].stop.by=="0:0x50E1" and $r[0].pc=="0:0x50E5" and $c.publications==$n and
       $c.max_age_states==450000 and $c.max_speed_age_states==null and
       $c.feedback_active==($mode=="feedback" and $n>=$seed) and
       $pins.owned_hsi==(if $mode=="feedback" then 65 else 0 end) and
       $pins.converter.seen[1]==(if $n<=8 then 24576 else $adc end) and
       $f.states>$a.store and $f.age_states==0 and $f.source==$a.source and $f.raw==$a.raw and
       $f.raw==$r[3].value and $f.reference==7646 and $f.speed_raw==$r[4].value and
       $f.rpm==$f.speed_raw/4 and $f.load_q15==([($f.raw*32768/7646|floor),65535]|min) and
       near($f.grams_inferred;kg($f.raw)*1000;1e-12);"publication \($n)") |
 if $n<$seed then
   check($s.status=="waiting" and $sector==null and $e.status=="stopped" and $e.point==null and
         $f.speed_states==null and $f.speed_raw==0;"startup \($n)")
 else
   check($s.status=="running" and $e.status=="conditional" and $e.point.rpm==$f.rpm and
         near($e.point.air_kg;kg($f.raw);1e-14) and $s.origin_states==$first.states and
         ($r[7].writes|map(.pc))==["0:0x344F","0:0x344F"] and
         $f.speed_writer=="0:0x344F" and $c.speed_update.writer==$f.speed_writer and
         $c.speed_update.states==$f.speed_states and $c.speed_update.raw==$f.speed_raw and
         $f.speed_age_states+$f.speed_states==$f.states and $f.speed_age_now_states==$f.speed_age_states;
         "point or speed at \($n)") |
   check($s.completed==($s.angle_deg/90|floor) and
         $s.last_cylinder==(if $s.completed==0 then null else [1,3,7,2,6,5,4,8][($s.completed-1)%8] end) and
         near($s.kinetic_j-$initial;$s.brake_j-$s.load_j;1e-7) and
         near($s.load_j;$load*radians($s.angle_deg);1e-7);"shaft energy or phase at \($n)") |
   # Reconstruct the latest sector from its angle and endpoint speeds.
   # Match on publication time, not on an air value that can be repeated.
   [$ix[:$n][] as $t | $all[$t].fill | select(.states==$s.latched_states)] as $matches |
   $matches[0] as $used |
   radians($s.angle_deg-90*$s.completed) as $angle |
   radians(6*$sector.start_rpm) as $w0 | radians(6*$s.rpm) as $w |
   ($f.states-9000000*2*$angle/($w+$w0)) as $start |
   check(($matches|length)==1 and $used.raw==$s.latched_raw and
         $sector.source==$used.source and $sector.source_writer==$used.source_writer and
         $sector.source_states==$used.source_states and $sector.source_states<$used.states and
         $used.states<=$sector.start_states and $sector.start_states<=$f.states and
         $sector.start_states==($start|ceil) and
         $sector.cylinder==[1,3,7,2,6,5,4,8][$s.completed%8] and
         near(($w*$w-$w0*$w0)/2;($sector.brake_nm-$load)*$angle;1e-7);
         "sector provenance, time or energy at \($n)") |
   if $n==$seed then
     check($s.completed==0 and $s.air_kg==0 and $s.latched_raw==$f.raw and $s.latched_states==$f.states and
           near($sector.brake_nm;$e.point.brake_nm;1e-7) and near($sector.start_rpm;$f.rpm;1e-8);
           "first sector")
   else
     $all[$ix[$i-1]] as $prev | $prev.shaft as $p | ($s.completed-$p.completed) as $cross |
     (if $cross==0 then 0 else $p.latched_raw+($cross-1)*$prev.fill.raw end) as $counts |
     (if $cross==0 then [$p.latched_raw,$p.latched_states] else [$prev.fill.raw,$prev.fill.states] end) as $latch |
     check($cross>=0 and [$s.latched_raw,$s.latched_states]==$latch and
           (if $cross==0 then $sector==$p.sector else $sector.start_states>$prev.fill.states end) and
           near($s.air_kg-$p.air_kg;kg($counts);1e-14);"sector latch or air at \($n)")
   end
 end |
 if $ARGS.named.view=="sectors" then
  [$mode,$rpm,$adc,$load,$n,$f.states,$f.source,$f.source_states,$f.raw,$s.latched_states,
   $s.latched_raw,$sector.source,$sector.source_states,$sector.source_writer,$sector.start_states,
   $sector.cylinder,$sector.start_rpm,$sector.brake_nm,$sector.misfire,$s.completed,$s.status]
 else
 [$mode,$rpm,$adc,$load,$n,$f.states,$pins.converter.seen[1],$r[5].value,$r[6].value,$a.input,
  $a.base,$a.prev,$a.target,$a.first,$a.second,$a.path,$a.normal,$f.source,$f.raw,$f.load_q15,
  $f.speed_raw,$f.speed_age_states,$e.point.air_kg,$e.point.brake_nm,$s.latched_raw,$s.latched_states,
  $s.completed,$s.air_kg,$s.rpm,$s.angle_deg,$s.brake_j,$s.load_j,$s.kinetic_j,$s.status] end] |
((if $ARGS.named.view=="sectors" then
 ["mode","seed_rpm","target_ext1","load_Nm","write","states","selected","source_at","raw","latched_fill",
  "latched_raw","latched_source","latched_source_at","latched_site","sector_start","cylinder","start_rpm",
  "brake_Nm","misfire","completed","status"]
 else ["mode","seed_rpm","target_ext1","load_Nm","write","states","ext1","meter","integral","input","base",
  "previous","target","first","second","path","normal","source","raw","q15","speed_raw","speed_age_states",
  "point_kg","point_Nm","latched_raw","latched_states","sectors","completed_kg","shaft_rpm","angle_deg",
  "brake_J","load_J","kinetic_J","status"] end),.[]) | @tsv
