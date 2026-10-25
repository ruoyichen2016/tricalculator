//! Complete Psionic pp.66-71: the thirty printed mantle power lists.
//! Membership and printed mantle level are independent of implemented effects.
//! These preserve the existing Divine Mind transcription without rewriting its
//! acquisition semantics. SRD Power Points supplies the ordinary level cost.
pub const MANTLES:&[&str]=&["Chaos","Communication","Conflict","Consumption","Corruption and Madness","Creation","Death","Deception","Destruction","Elements","Energy","Evil","Fate","Force","Freedom","Good","Guardian","Justice","Knowledge","Law","Life","Light and Darkness","Magic","Mental Power","Natural World","Pain and Suffering","Physical Power","The Planes","Repose","Time"];

pub fn canonical(mantle:&str)->Option<&'static str> {
    MANTLES.iter().copied().find(|name|name.eq_ignore_ascii_case(mantle.trim()))
}

pub fn powers(mantle:&str)->Option<&'static [(u32,&'static str)]> {
    let list:&[(u32,&str)]=match mantle.trim().to_ascii_lowercase().as_str() {
            "chaos"=>&[(1,"Destiny Dissonance"),(1,"Matter Agitation"),(2,"Distracting Shout"),(4,"Personality Parasite"),(5,"Catapsi"),(6,"Inconstant Location"),(8,"Chaos Fissure")],
            "communication"=>&[(1,"Attraction"),(1,"Charm, Psionic"),(1,"Missive"),(1,"Telempathic Projection"),(2,"Missive, Mass"),(2,"Suggestion, Psionic"),(2,"Tongues, Psionic"),(4,"Correspond"),(5,"Metaconcert"),(9,"Metafaculty")],
            "conflict"=>&[(1,"Metaphysical Weapon"),(1,"Prescience, Offensive"),(2,"Psionic Lion's Charge"),(3,"Dimension Slide"),(4,"Immovability"),(5,"Psychic Crush"),(5,"Graft Weapon"),(8,"Spirit of War")],
            "consumption"=>&[(1,"Hungry Touch"),(2,"Feat Leech"),(4,"Power Leech"),(7,"Power Thief"),(7,"Decerebrate"),(9,"Apopsi")],
            "corruption and madness"=>&[(1,"Daze, Psionic"),(1,"Primal Fear"),(2,"Brain Lock"),(3,"Mental Turmoil"),(4,"Mindwipe"),(7,"Decerebrate"),(7,"Insanity"),(9,"Microcosm")],
            "death"=>&[(1,"Stygian Discernment"),(2,"Stygian Ray"),(3,"Speak with Dead, Psionic"),(4,"Death Urge"),(5,"Stygian Dominion"),(7,"Crisis of Life"),(8,"Recall Death"),(8,"Stygian Veil")],
            "deception"=>&[(1,"Charm, Psionic"),(2,"Cloud Mind"),(2,"Concealing Amorpha"),(3,"False Sensory Input"),(3,"Escape Detection"),(6,"Cloud Mind, Mass"),(8,"Bend Reality")],
            "destruction"=>&[(1,"Dissipating Touch"),(2,"Dissolving Touch"),(2,"Dissolving Weapon"),(3,"Dispel Psionics"),(6,"Disintegrate, Psionic"),(7,"Ultrablast"),(9,"Intellect Bomb")],
            "elements"=>&[(1,"Control Flames"),(1,"Elemental Steward"),(2,"Control Air"),(2,"Earth Walk"),(3,"Breathless"),(5,"Adapt Body"),(6,"Blackstone Hammer"),(9,"Tornado Blast")],
            "evil"=>&[(1,"Protection from Good, Psionic"),(2,"Death Knell, Psionic"),(4,"Planar Apotheosis"),(5,"Fiendish Conduit"),(6,"Planar Embrace"),(8,"Dark Despair")],
            "good"=>&[(1,"Protection from Evil, Psionic"),(2,"Empathic Transfer"),(4,"Planar Apotheosis"),(5,"Celestial Conduit"),(6,"Planar Embrace"),(8,"Greater Glory")],
            "fate"=>&[(1,"Precognition, Defensive"),(1,"Precognition, Offensive"),(2,"Clairvoyant Sense"),(4,"Remote Viewing"),(6,"Precognition, Greater"),(7,"Fate of One"),(9,"Metafaculty")],
            "justice"=>&[(1,"Call Weaponry"),(2,"Call Armor"),(2,"Incite Bravery"),(2,"Zone of Truth, Psionic"),(4,"Aura Sight"),(4,"Discern Lies, Psionic"),(5,"True Seeing, Psionic"),(6,"Perfect Riposte"),(7,"Reddopsi")],
            "knowledge"=>&[(1,"Call to Mind"),(1,"Detect Psionics"),(1,"Detect Teleportation"),(1,"Know Direction and Location"),(2,"Detect Hostile Intent"),(2,"Identify, Psionic"),(2,"Object Reading"),(3,"Touchsight"),(4,"Detect Remote Viewing"),(4,"Trace Teleport"),(6,"Psychometry")],
            "law"=>&[(1,"Grip of Iron"),(1,"Hammer"),(2,"Psionic Lock"),(3,"Heavy Earth"),(4,"Immovability"),(4,"Steadfast Perception"),(5,"Tower of Iron Will"),(8,"Iron Body, Psionic"),(9,"Timeless Body")],
            "life"=>&[(1,"Touch of Health"),(2,"From the Brink"),(3,"Body Purification"),(4,"Stygian Ward"),(5,"Psionic Revivify"),(6,"Mend Wounds"),(6,"Restoration, Psionic"),(8,"True Metabolism")],
            "light and darkness"=>&[(1,"Control Light"),(1,"Elfsight"),(1,"My Light"),(2,"Claws of Darkness"),(4,"Light Beam"),(5,"Shadow Walk, Psionic"),(8,"Light Burst")],
            "magic"=>&[(1,"Metaphysical Weapon"),(3,"Dispel Psionics"),(5,"Power Resistance"),(6,"Analyze Dweomer, Psionic"),(6,"Null Psionics Field"),(8,"Protection from Spells, Psionic")],
            "pain and suffering"=>&[(1,"Disable"),(2,"Inflict Pain"),(2,"Recall Agony"),(3,"Empathic Transfer, Hostile"),(3,"Share Pain, Forced"),(4,"Empathic Feedback"),(5,"Psychotic Break"),(6,"Fuse Flesh"),(9,"Affinity Field, Pain")],
            "freedom"=>&[(1,"Dimension Hop"),(2,"Hustle"),(4,"Fly, Psionic"),(5,"Freedom of Movement, Psionic"),(5,"Teleport, Psionic"),(6,"Evade Burst"),(8,"Teleport, Psionic Greater")],
            "guardian"=>&[(1,"Deaden Blow"),(1,"Thicken Skin"),(2,"Damp Power"),(3,"Dispel Psionics"),(4,"Wall of Ectoplasm"),(5,"Protection from Psionics"),(6,"Mind over Energy"),(8,"Iron Body, Psionic")],
            "natural world"=>&[(1,"Chameleon"),(1,"Metaphysical Claw"),(1,"Stone Mind"),(2,"Animal Affinity"),(2,"Psionic Scent"),(4,"Metamorphosis"),(5,"Oak Body"),(7,"Animate Plants, Psionic"),(9,"Earthquake, Psionic")],
            "mental power"=>&[(1,"Mind Thrust"),(2,"Id Insinuation"),(2,"Mental Disruption"),(3,"Mind Trap"),(4,"Intellect Fortress"),(5,"Psychic Crush"),(6,"Cranial Deluge"),(8,"Hypercognition")],
            "physical power"=>&[(1,"Adrenaline Boost"),(1,"Vigor"),(2,"Animal Affinity"),(3,"Graft Weapon"),(5,"Psychofeedback"),(7,"Oak Body"),(8,"True Metabolism")],
            "creation"=>&[(1,"Astral Construct"),(1,"Minor Creation, Psionic"),(4,"Fabricate, Psionic"),(5,"Major Creation, Psionic"),(6,"Fabricate, Greater Psionic"),(9,"True Creation")],
            "energy"=>&[(1,"Energy Ray"),(2,"Energy Push"),(3,"Energy Bolt"),(3,"Energy Burst"),(3,"Energy Wall"),(5,"Energy Manipulation"),(7,"Energy Wave")],
            "force"=>&[(1,"Force Screen"),(1,"Deflection Field"),(2,"Concussion Blast"),(3,"Telekinetic Force"),(3,"Ethereal Volley"),(4,"Telekinetic Maneuver"),(6,"Concussive Detonation"),(8,"Telekinetic Sphere, Psionic")],
            "time"=>&[(1,"Deceleration"),(2,"Sustenance"),(3,"Time Hop"),(5,"Anticipatory Strike"),(6,"Temporal Acceleration"),(8,"Time Hop, Mass"),(9,"Time Regression")],
            "repose"=>&[(1,"Empty Mind"),(2,"Serenity"),(2,"Empathic Transfer"),(3,"Solicit Psicrystal"),(4,"Steadfast Perception"),(6,"Suspend Life"),(7,"Mind Blank, Personal")],
            "the planes"=>&[(1,"Astral Traveler"),(3,"Astral Caravan"),(4,"Dimensional Anchor, Psionic"),(4,"Dismissal, Psionic"),(5,"Plane Shift, Psionic"),(6,"Planar Champion"),(7,"Ethereal Jaunt, Psionic"),(9,"Etherealness, Psionic")],
            _=>return None,
        };
    Some(list)
}

/// SRD Psionic Powers Overview, Power Points: ordinary base cost by level.
/// Explicit source-specific exceptions must be represented before accepting a
/// different cost; discounts and augmentation are not learning shortcuts here.
pub fn minimum_cost(power_level:u32)->Option<u32> {
    if (1..=9).contains(&power_level) {Some(2*power_level-1)} else {None}
}
