# C2: reduce one run only after checking the load, every store and the mechanics.
def check($ok; $why): if $ok then . else error($why) end;
def near($x;$y;$tol): (($x-$y)|fabs)<$tol;
def kg($raw): ($raw*0.45359237/4194304);
def order: [1,3,7,2,6,5,4,8];
. as $all |
check(length>0 and all(.[];.ok==true and (.illegal//0)==0 and
      (.watchdog_resets//0)==0 and (.rejected//0)==0);"bench or source failure") |
check(.[0].cmd=="load" and .[0].size==262144 and .[0].identity.calibration=="7755a0f9c36527cb"
      and .[0].edits==0 and .[0].states_per_second==7000000; "expected the full stock R1 image") |
[range(length)|select($all[.].cmd=="charge")] as $idx |
[range(length)|select($all[.].cmd=="set_ext")] as $steps |
check(($idx|length)==64 and $steps==[4,$idx[7]+11] and
      all($steps[]; $all[.].applied) and $all[4].seen==24576 and $all[$steps[1]].seen==$adc
      and length==$idx[63]+11; "wrong observation count or input step") |
(if $rpm==1200 then 2 else 7 end) as $seed |
# C2 heavy-load feedback runs expire before all 64 attempts complete.
# Require the observed prefix, then verify every non-stop instead of
# treating a spent instruction budget as another fill.
(if $rpm==1200 and $mode=="feedback" and $load==350
 then (if $adc==32768 then 45 else 46 end) else 64 end) as $end |
$all[$idx[$seed-1]].fill as $first |
(0.5*($first.rpm*3.141592653589793/30|. * .)) as $initial |
[range(64) as $i | $idx[$i] as $k | ($i+1) as $n | $all[$k] as $c |
 $c.fill as $f | $c.shaft as $s | $c.engine as $e |
 $all[$k-1:$k+11] as $r |
 check(($c|has("max_speed_age_states")) and $c.max_speed_age_states==null and
       ($f|has("speed_age_now_states")) and
       (if $f.speed_states==null then $f.speed_age_now_states==null and $f.speed_age_states==null
        else $f.speed_age_now_states==$f.speed_age_states+$f.age_states and
             $f.speed_age_now_states+$f.speed_states==$f.states+$f.age_states end);
       "paired speed or default policy at \($n)") |
 if $n>$end then
   $all[$idx[$end-1]] as $last |
   check($r[0].stop==null and $r[0].instructions==400000 and $c.publications==$end
         and $c.feedback_active and $c.max_age_states==350000 and $f.age_states>$c.max_age_states
         and ($f|del(.age_states,.speed_age_now_states,.source_age_now_states))==
             ($last.fill|del(.age_states,.speed_age_now_states,.source_age_now_states))
         and $f.source_age_now_states==$f.source_age_states+$f.age_states and
         $f.age_states>$all[$idx[$i-1]].fill.age_states and
         $s.status=="stale" and $s==$all[$idx[$end]].shaft and
         $s.stale_after_states==($last.fill.states+$c.max_age_states) and
         $e.status=="stale" and $e.point==null and $s.rpm>0
         and $c.speed_update.raw==$r[10].value and
         ($r[11].writes|length)==2 and all($r[11].writes[];.pc==$c.speed_update.writer)
         and ($n<64 or ($c.speed_update.raw==0 and $c.speed_update.writer=="8:0x3F99"));
         "unexpected post-expiry state at attempt \($n)") |
   if $n==$end+1 then
     [$mode,$rpm,$adc,$load,null,($f.states+$f.age_states),null,null,null,null,null,
      null,null,$e.status,null,null,$s.status,$s.latched_raw,$s.latched_states,$s.completed,
      $s.air_kg,$s.rpm,$s.angle_deg,$s.brake_j,$s.load_j,$s.kinetic_j,"expired",
      $c.speed_update.raw,$c.speed_update.writer]
   else empty end
 else
 (if $r[2].value>=128 then ["crank",$r[4].value]
  elif ($r[3].value%2)==1 then ["alternate",$r[5].value]
  else ["normal",$r[6].value] end) as $arm |
 $c.saved_copy as $copy |
 ([$idx[0:$i][]|$all[.].fill|select(.states<=$copy.read_states)]|last) as $prior |
 check($copy.fill_states==$prior.states and $copy.source_states==$prior.source_states and
       $copy.source_writer==$prior.source_writer and $copy.raw==($prior.raw//2097);
       "background attribution at \($n)") |
 check($f.source_writer==({"crank":"0:0x7838","alternate":"0:0x7DA7","normal":"0:0x4001"}[$arm[0]])
       and $f.source_states!=null and $f.source_states+$f.source_age_states==$f.states
       and $f.source_age_now_states==$f.source_age_states
       and $c.saved_copy.raw==$r[8].value and $c.saved_copy.read_states<$c.saved_copy.states
       and $c.saved_copy.states<$f.states; "source or background clock at \($n)") |
 check($r[0].stop.by=="0:0x4031" and $r[0].pc=="0:0x4034" and $c.publications==$n
       and $f.age_states==0 and $f.source==$arm[0] and $f.raw==$arm[1] and $f.raw==$r[7].value
       and $f.reference==6514 and $f.load_q15==([($f.raw*32768/6514|floor),65535]|min)
       and $f.speed_raw==$r[10].value and $f.rpm==$f.speed_raw/4
       and near($f.grams_inferred;kg($f.raw)*1000;1e-12)
       and $c.feedback_active==($mode=="feedback" and $n>=$seed);
       "writer, selection, scale or feedback at \($n)") |
 if $n<$seed then
   check($s.status=="waiting" and $e.status=="stopped" and $e.point==null and
         $f.speed_states==null and $f.speed_raw==0; "startup at \($n)")
 else
   check($s.status=="running" and $e.status=="conditional" and $e.point.rpm==$f.rpm
         and near($e.point.air_kg;kg($f.raw);1e-14) and $s.origin_states==$first.states
         and ($r[11].writes|length)==2 and all($r[11].writes[];.pc=="8:0x4006")
         and $f.speed_writer=="8:0x4006" and $c.speed_update.writer==$f.speed_writer
         and $f.speed_states==$c.speed_update.states and $f.speed_raw==$c.speed_update.raw
         and $f.speed_age_states+$f.speed_states==$f.states; "motion or speed evidence at \($n)") |
   check($s.completed==($s.angle_deg/90|floor) and
         $s.last_cylinder==(if $s.completed==0 then null else order[($s.completed-1)%8] end)
         and near($s.kinetic_j-$initial;$s.brake_j-$s.load_j;1e-7) and
         near($s.load_j;$load*$s.angle_deg*3.141592653589793/180;1e-7);
         "sector count, cylinder or work at \($n)") |
   if $n==$seed then
     check($s.completed==0 and $s.air_kg==0 and $s.latched_raw==$f.raw and $s.latched_states==$f.states;
           "first sector")
   else
     $all[$idx[$i-1]] as $prev | $prev.shaft as $p | ($s.completed-$p.completed) as $cross |
     # Crossings are integrated before this store. The first uses the old latch,
     # further crossings use the preceding publication, never the new one.
     (if $cross==0 then 0 else $p.latched_raw+($cross-1)*$prev.fill.raw end) as $counts |
     (if $cross==0 then [$p.latched_raw,$p.latched_states] else [$prev.fill.raw,$prev.fill.states] end) as $latch |
     check($cross>=0 and [$s.latched_raw,$s.latched_states]==$latch and
           near($s.air_kg-$p.air_kg;kg($counts);1e-14); "latched or completed air at \($n)")
   end
 end |
 [$mode,$rpm,$adc,$load,$n,$f.states,$f.source,$f.raw,$r[8].value,$r[9].value,$f.load_q15,
  $f.speed_raw,$f.speed_age_states,$e.status,$e.point.air_kg,$e.point.brake_nm,$s.status,
  $s.latched_raw,$s.latched_states,$s.completed,$s.air_kg,$s.rpm,$s.angle_deg,$s.brake_j,$s.load_j,$s.kinetic_j,
  "fill",$c.speed_update.raw,$c.speed_update.writer] end] |
(["mode","seed_rpm","target_ext1","load_Nm","write","states","source","raw","saved","integral","q15",
  "speed_raw","speed_age_states","point_status","point_kg","point_Nm","shaft_status","latched_raw",
  "latched_states","sectors","completed_kg","shaft_rpm","angle_deg","brake_J","load_J","kinetic_J",
  "event","latest_speed_raw","latest_writer"],.[]) | @tsv
