// Deterministic tutor used when no on-device model is available (no WebGPU,
// low memory, or the learner declines the download). It keeps practice
// usable: it replies in the target language, catches a few common patterns,
// and scores conservatively. It is honest about being basic in the UI.

import type { Correction, LanguageCode, TutorTurn } from "../api/types";
import { Store } from "../state/store";
import type { EngineStatus, TutorEngine, TutorRequest } from "./engine";

export const RULES_MODEL_ID = "rules-v1";

/** Short replies per target language, cycled through by turn number. */
const REPLIES: Record<LanguageCode, { open: string[]; food: string[] }> = {
  en: {
    open: ["That's interesting! Tell me more.", "Nice! What else?", "I see. Why do you think so?", "Great. What do you like to do on weekends?"],
    food: ["Sure! Anything else?", "Would you like something to drink?", "Of course. Is that for here or to take away?", "Your total is 120 rupees."],
  },
  hi: {
    open: ["बहुत अच्छा! और बताइए।", "अच्छा! और क्या?", "समझ गया। आप ऐसा क्यों सोचते हैं?", "बढ़िया। आपको छुट्टी के दिन क्या करना पसंद है?"],
    food: ["ज़रूर! और कुछ?", "क्या आप कुछ पीना चाहेंगे?", "बिल्कुल। यहीं खाएँगे या पैक कर दूँ?", "कुल 120 रुपये हुए।"],
  },
  ta: {
    open: ["சுவாரஸ்யமாக இருக்கிறது! இன்னும் சொல்லுங்கள்.", "நல்லது! வேறு என்ன?", "புரிகிறது. ஏன் அப்படி நினைக்கிறீர்கள்?", "அருமை. விடுமுறை நாளில் என்ன செய்ய விரும்புவீர்கள்?"],
    food: ["சரி! வேறு ஏதாவது?", "குடிக்க ஏதாவது வேண்டுமா?", "கண்டிப்பாக. இங்கே சாப்பிடுகிறீர்களா, பார்சலா?", "மொத்தம் 120 ரூபாய்."],
  },
  te: {
    open: ["ఆసక్తికరంగా ఉంది! ఇంకా చెప్పండి.", "బాగుంది! ఇంకేంటి?", "అర్థమైంది. మీరు అలా ఎందుకు అనుకుంటున్నారు?", "చాలా బాగుంది. సెలవు రోజున ఏం చేయడం ఇష్టం?"],
    food: ["సరే! ఇంకేమైనా?", "ఏమైనా తాగడానికి కావాలా?", "తప్పకుండా. ఇక్కడ తింటారా, పార్సిల్ కావాలా?", "మొత్తం 120 రూపాయలు."],
  },
};

/** One-sentence explanations, in the teaching language. */
const EXPLAIN: Record<string, Record<LanguageCode, string>> = {
  polite_request: {
    en: "\"I'd like\" sounds more polite than \"I want\" when asking for something.",
    hi: "कुछ माँगते समय \"I want\" की जगह \"I'd like\" ज़्यादा विनम्र लगता है।",
    ta: "ஏதாவது கேட்கும்போது \"I want\" என்பதை விட \"I'd like\" அதிக மரியாதையாக ஒலிக்கும்.",
    te: "ఏదైనా అడిగేటప్పుడు \"I want\" కంటే \"I'd like\" ఎక్కువ మర్యాదగా ఉంటుంది.",
  },
  capital_i: {
    en: "In English, the word \"I\" is always written as a capital letter.",
    hi: "अंग्रेज़ी में \"I\" (मैं) हमेशा बड़े अक्षर में लिखा जाता है।",
    ta: "ஆங்கிலத்தில் \"I\" (நான்) எப்போதும் பெரிய எழுத்தில் எழுதப்படும்.",
    te: "ఇంగ్లీషులో \"I\" (నేను) ఎప్పుడూ పెద్ద అక్షరంలోనే రాస్తారు.",
  },
  wrong_script: {
    en: "Try writing in the language you are learning. It's fine to make mistakes!",
    hi: "जो भाषा आप सीख रहे हैं, उसी में लिखने की कोशिश करें। गलतियाँ करना ठीक है!",
    ta: "நீங்கள் கற்கும் மொழியிலேயே எழுத முயலுங்கள். தவறு செய்வது பரவாயில்லை!",
    te: "మీరు నేర్చుకుంటున్న భాషలోనే రాయడానికి ప్రయత్నించండి. తప్పులు చేయడం పర్వాలేదు!",
  },
};

/** Unicode script ranges, to notice when a learner writes in the wrong script. */
const SCRIPT: Record<LanguageCode, RegExp> = {
  en: /[A-Za-z]/,
  hi: /[ऀ-ॿ]/,
  ta: /[஀-௿]/,
  te: /[ఀ-౿]/,
};

export class RulesEngine implements TutorEngine {
  readonly kind = "rules" as const;
  readonly modelId = RULES_MODEL_ID;
  readonly status = new Store<EngineStatus>({ state: "ready" });

  async load(): Promise<void> {}
  async dispose(): Promise<void> {}

  async respond(req: TutorRequest): Promise<TutorTurn> {
    return evaluateWithRules(req);
  }
}

export function evaluateWithRules(req: TutorRequest): TutorTurn {
  const target = req.learner.target_language;
  const teach = req.learner.teaching_language;
  const text = req.learnerMessage.trim();
  const words = text.split(/\s+/).filter(Boolean).length;
  const corrections: Correction[] = [];
  let natural: string | null = null;

  const inTargetScript = SCRIPT[target].test(text);
  if (!inTargetScript && target !== "en") {
    corrections.push({
      category: "vocabulary",
      severity: "moderate",
      error_code: `${target}.vocabulary.other`,
      excerpt: text.slice(0, 60),
      suggestion: REPLIES[target].open[0]!.split(/[.!?।]/)[0]!,
      explanation: EXPLAIN.wrong_script![teach],
    });
  }

  if (target === "en") {
    const want = text.match(/^i\s+want\b/i);
    if (want) {
      natural = `I'd like${text.slice(want[0].length)}`.replace(/\.?$/, ", please.");
      corrections.push({
        category: "natural_expression",
        severity: "minor",
        error_code: "en.politeness.want_vs_would_like",
        excerpt: want[0],
        suggestion: "I'd like",
        explanation: EXPLAIN.polite_request![teach],
      });
    }
    if (/(^|\s)i(\s|'|$)/.test(text)) {
      corrections.push({
        category: "spelling",
        severity: "minor",
        error_code: "en.spelling.capital_i",
        excerpt: "i",
        suggestion: "I",
        explanation: EXPLAIN.capital_i![teach],
      });
    }
  }

  const isFood = /food|restaurant|order/.test(`${req.scenario?.slug ?? ""} ${JSON.stringify(req.scenario?.brief ?? {})}`);
  const bank = isFood ? REPLIES[target].food : REPLIES[target].open;
  const turnNo = req.history.filter((m) => m.role === "learner").length;
  const reply = bank[turnNo % bank.length]!;

  const penalty = corrections.filter((c) => c.category !== "spelling").length * 0.15;
  return {
    reply,
    understandable: words > 0 && (inTargetScript || target === "en"),
    natural_alternative: natural,
    corrections: corrections.slice(0, 2),
    scores: {
      grammar: Math.max(0, 0.75 - penalty),
      vocabulary: inTargetScript ? 0.7 : 0.2,
      fluency: Math.min(1, words / 10),
      task: isFood && turnNo >= 3 ? 1 : 0.5,
    },
    task_completed: isFood && turnNo >= 3,
  };
}
