//! CAr Table 1-1 and p.7: chronological invocation learning and same/lower-grade replacement.
use crate::{CharacterDraft,Engine};
use pcgen_core::warlock::*;
use std::collections::BTreeSet;
fn canonical(name:&str)->Result<(String,InvocationGrade),String> {
    invocation_catalog().into_iter().find(|(entry,_)|entry.eq_ignore_ascii_case(name.trim()))
        .map(|(entry,grade)|(entry.to_owned(),grade)).ok_or("Unknown Complete Arcane invocation".into())
}
fn apply(known:&mut BTreeSet<String>,level:u32,choice:&InvocationAcquisition)->Result<(),String> {
    let (learned,grade)=canonical(&choice.learned)?;
    if grade>invocation_grade_limit(level) || known.contains(&learned) {return Err("Invocation must be new and within the grade available at acquisition".into());}
    if let Some(replacement)=&choice.replacement {
        let (old,old_grade)=canonical(&replacement.old)?;let (new,new_grade)=canonical(&replacement.new)?;
        if !known.contains(&old) || old==new || new==learned || known.contains(&new) || new_grade>old_grade {return Err("Replace one previously known invocation with a different unknown invocation of the same or a lower grade".into());}
        known.remove(&old);known.insert(new);
    }
    known.insert(learned);Ok(())
}
impl Engine {
    pub fn warlock_known_invocations(&self,d:&CharacterDraft)->Result<Vec<String>,String> {
        let mut known=BTreeSet::new();let level=d.level_in_class("Warlock");
        for (index,(acquired,choice)) in d.warlock_invocations.iter().enumerate() {
            if INVOCATION_LEVELS.get(index)!=Some(acquired) || *acquired>level {return Err("Invocation history must follow acquired Warlock learning levels without gaps".into());}
            apply(&mut known,*acquired,choice)?;
        }
        Ok(known.into_iter().collect())
    }
    pub fn learn_warlock_invocation(&self,d:&CharacterDraft,name:&str,replacement:Option<InvocationReplacement>)->Result<CharacterDraft,String> {
        if d.build_history.is_some() {return Err("Invocation acquisition through materialized advancement history is not yet supported".into());}
        let known=self.warlock_known_invocations(d)?;
        let acquired=*INVOCATION_LEVELS.get(d.warlock_invocations.len()).ok_or("All twenty-level base Warlock invocation choices are already recorded")?;
        if acquired>d.level_in_class("Warlock") {return Err("Acquire the next Warlock invocation learning level first".into());}
        let choice=InvocationAcquisition {learned:canonical(name)?.0,replacement:replacement.map(|replacement|->Result<InvocationReplacement,String>{Ok(InvocationReplacement {old:canonical(&replacement.old)?.0,new:canonical(&replacement.new)?.0})}).transpose()?};
        let mut known: BTreeSet<_>=known.into_iter().collect();apply(&mut known,acquired,&choice)?;
        let mut result=d.clone();result.warlock_invocations.insert(acquired,choice);
        result.class_play.revision=result.class_play.revision.checked_add(1).ok_or("Revision overflow")?;
        Ok(result)
    }
}
