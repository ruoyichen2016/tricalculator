% gladius-sheet.cls — Self-contained LuaLaTeX Neo-Arcane / Ink-Saver character sheet class.
% Self-contained PDF 1.7 vector architecture with zero external drawing/box packages.
% Uses PDF 1.7 vector literals (\pdfextension literal + \AddToHook{shipout/background})
% via gladius-draw.lua and seals Lua/TeX I/O primitives before character data loads.

\NeedsTeXFormat{LaTeX2e}
\ProvidesClass{gladius-sheet}[2026/12/05 v1.0 Gladius Neo-Arcane Character Sheet]

\newcommand{\gladius@theme}{neo-arcane}
\newif\ifgladius@inksaver
\gladius@inksaverfalse
\DeclareOption{neo-arcane}{\renewcommand{\gladius@theme}{neo-arcane}\gladius@inksaverfalse}
\DeclareOption{ink-saver}{\renewcommand{\gladius@theme}{ink-saver}\gladius@inksavertrue}
\ProcessOptions\relax

\LoadClass[10pt,letterpaper]{article}

% Disable .aux/.toc/.out writes for clean single-pass sandboxed compilation.
\nofiles

% Deterministic PDF 1.7 metadata suppression (creation/mod dates, PTEX banners).
\pdfvariable suppressoptionalinfo 767

\RequirePackage[
  letterpaper,
  left=0.42in,
  right=0.42in,
  top=0.40in,
  bottom=0.42in,
  nohead,
  nofoot
]{geometry}
\RequirePackage{xcolor}
\RequirePackage{fontspec}
\RequirePackage{array}
\RequirePackage{booktabs}
\RequirePackage{tabularx}
\RequirePackage{multicol}

% OpenType typography: Alegreya (display/serif) + Lato (UI/tables)
% with automatic HarfBuzz fallback to Noto Serif CJK SC & Noto Sans CJK SC
% (gracefully falling back to Droid Sans Fallback or Latin-only fonts when
% CJK fonts are absent so compilation never fails on minimal TeX Live hosts).
\newif\ifgladius@hascjk
\gladius@hascjkfalse
\newif\ifgladius@serifcjk
\gladius@serifcjkfalse
\newif\ifgladius@sanscjk
\gladius@sanscjkfalse

\IfFontExistsTF{Noto Serif CJK SC}{%
  \gladius@hascjktrue
  \gladius@serifcjktrue
  \directlua{
    if luaotfload and luaotfload.add_fallback then
      luaotfload.add_fallback("gladius_serif_cjk", { "Noto Serif CJK SC:mode=harf;" })
      luaotfload.add_fallback("gladius_serif_cjk_bold", { "Noto Serif CJK SC Bold:mode=harf;" })
    end
  }%
}{%
  \IfFontExistsTF{Droid Sans Fallback}{%
    \gladius@hascjktrue
    \gladius@serifcjktrue
    \directlua{
      if luaotfload and luaotfload.add_fallback then
        luaotfload.add_fallback("gladius_serif_cjk", { "Droid Sans Fallback:mode=harf;" })
        luaotfload.add_fallback("gladius_serif_cjk_bold", { "Droid Sans Fallback:mode=harf;" })
      end
    }%
  }{}%
}

\IfFontExistsTF{Noto Sans CJK SC}{%
  \gladius@hascjktrue
  \gladius@sanscjktrue
  \directlua{
    if luaotfload and luaotfload.add_fallback then
      luaotfload.add_fallback("gladius_sans_cjk", { "Noto Sans CJK SC:mode=harf;" })
      luaotfload.add_fallback("gladius_sans_cjk_bold", { "Noto Sans CJK SC Bold:mode=harf;" })
    end
  }%
}{%
  \IfFontExistsTF{Droid Sans Fallback}{%
    \gladius@hascjktrue
    \gladius@sanscjktrue
    \directlua{
      if luaotfload and luaotfload.add_fallback then
        luaotfload.add_fallback("gladius_sans_cjk", { "Droid Sans Fallback:mode=harf;" })
        luaotfload.add_fallback("gladius_sans_cjk_bold", { "Droid Sans Fallback:mode=harf;" })
      end
    }%
  }{}%
}

\IfFontExistsTF{Alegreya}{%
  \ifgladius@serifcjk
    \setmainfont{Alegreya}[
      RawFeature={fallback=gladius_serif_cjk},
      BoldFeatures={RawFeature={fallback=gladius_serif_cjk_bold}},
      BoldItalicFont={Alegreya Bold},
    ]%
  \else
    \setmainfont{Alegreya}[BoldItalicFont={Alegreya Bold}]%
  \fi
}{%
  \IfFontExistsTF{DejaVu Serif}{%
    \ifgladius@serifcjk
      \setmainfont{DejaVu Serif}[
        RawFeature={fallback=gladius_serif_cjk},
        BoldFeatures={RawFeature={fallback=gladius_serif_cjk_bold}},
      ]%
    \else
      \setmainfont{DejaVu Serif}%
    \fi
  }{}%
}

\IfFontExistsTF{Lato}{%
  \ifgladius@sanscjk
    \setsansfont{Lato}[
      RawFeature={fallback=gladius_sans_cjk},
      BoldFeatures={RawFeature={fallback=gladius_sans_cjk_bold}},
      ItalicFont={Lato Light},
      BoldItalicFont={Lato Bold},
    ]%
  \else
    \setsansfont{Lato}[ItalicFont={Lato Light}, BoldItalicFont={Lato Bold}]%
  \fi
}{%
  \IfFontExistsTF{DejaVu Sans}{%
    \ifgladius@sanscjk
      \setsansfont{DejaVu Sans}[
        RawFeature={fallback=gladius_sans_cjk},
        BoldFeatures={RawFeature={fallback=gladius_sans_cjk_bold}},
      ]%
    \else
      \setsansfont{DejaVu Sans}%
    \fi
  }{}%
}

% Theme color definitions synchronized with gladius-draw.lua.
\definecolor{GladiusCanvas}{HTML}{FAF6EE}
\definecolor{GladiusCardBg}{HTML}{FDFBF7}
\definecolor{GladiusBand}{HTML}{F1EADC}
\definecolor{GladiusInk}{HTML}{1C1917}
\definecolor{GladiusMuted}{HTML}{57534E}
\definecolor{GladiusGold}{HTML}{B08D57}
\definecolor{GladiusGoldDark}{HTML}{8C6A36}
\definecolor{GladiusArcane}{HTML}{2E4057}
\definecolor{GladiusAlert}{HTML}{8B2635}
\definecolor{GladiusAlertBg}{HTML}{F9ECED}

\newcommand{\gladius@apply@inksaver}{%
  \definecolor{GladiusCanvas}{HTML}{FFFFFF}%
  \definecolor{GladiusCardBg}{HTML}{FFFFFF}%
  \definecolor{GladiusBand}{HTML}{F2F4F6}%
  \definecolor{GladiusInk}{HTML}{111111}%
  \definecolor{GladiusMuted}{HTML}{4B5563}%
  \definecolor{GladiusGold}{HTML}{64748B}%
  \definecolor{GladiusGoldDark}{HTML}{334155}%
  \definecolor{GladiusArcane}{HTML}{334155}%
  \definecolor{GladiusAlert}{HTML}{1F2937}%
  \definecolor{GladiusAlertBg}{HTML}{F3F4F6}%
}

% Load gladius-draw.lua and register fixed-signature \luafunction slots 9001..9007.
% After \AtBeginDocument seals Wall 2, ZERO arbitrary-string Lua execution remains.
\directlua{
  gladius_draw = dofile("gladius-draw.lua")
  gladius_draw.set_theme("\gladius@theme")
  gladius_draw.register_callbacks()
}
\ifgladius@inksaver
  \gladius@apply@inksaver
\fi

% Full-page vector background and corner flourishes on every shipped-out page.
\AddToHook{shipout/background}{%
  \put(0,0){\luafunction9001}%
}

\pagestyle{empty}
\setlength{\parindent}{0pt}
\setlength{\parskip}{0pt}
\setlength{\tabcolsep}{3.5pt}
\renewcommand{\arraystretch}{1.10}
\tolerance=1200
\emergencystretch=1.2em
\color{GladiusInk}

% Semantic typography size macros (all pre-materialized before Wall 2 seals Lua globals).
\newcommand{\gladiusFontMicro}{\fontsize{6.2}{7.2}\selectfont}
\newcommand{\gladiusFontCaption}{\fontsize{6.8}{8.2}\selectfont}
\newcommand{\gladiusFontTable}{\fontsize{7.5}{9.2}\selectfont}
\newcommand{\gladiusFontBody}{\fontsize{8.5}{10.5}\selectfont}
\newcommand{\gladiusFontSubhead}{\fontsize{10}{12}\selectfont}
\newcommand{\gladiusFontNum}{\fontsize{13}{14}\selectfont}
\newcommand{\gladiusFontHero}{\fontsize{16}{18}\selectfont}
\newcommand{\gladiusFontMono}{\fontsize{20}{22}\selectfont}

% Helper to neutralize any control sequence name (including @ and : expl3 aliases).
\newcommand{\gladius@seal@cs}[1]{%
  \expandafter\let\csname #1\endcsname\relax
}

% Pre-materialize all font shapes, math fonts ($x$ for tabularx), & CJK fallback
% glyphs, then seal Wall 2: wipe Lua globals + package/require caches and neutralize
% ALL TeX, LaTeX2e, and expl3 file I/O & arbitrary Lua-exec primitives BEFORE any
% character data macros are expanded.
\newsavebox{\gladius@fontpreload}
\newcommand{\gladius@preload@one}[1]{%
  {#1$x$\rmfamily A\textbf{A}\textit{A}\ifgladius@hascjk 剑\textbf{剑}\fi%
   \sffamily A\textbf{A}\textit{A}\ifgladius@hascjk 剑\textbf{剑}\fi}%
}
\AtBeginDocument{%
  \sbox{\gladius@fontpreload}{%
    \gladius@preload@one{\gladiusFontMicro}%
    \gladius@preload@one{\gladiusFontCaption}%
    \gladius@preload@one{\gladiusFontTable}%
    \gladius@preload@one{\gladiusFontBody}%
    \gladius@preload@one{\gladiusFontSubhead}%
    \gladius@preload@one{\gladiusFontNum}%
    \gladius@preload@one{\gladiusFontHero}%
    \gladius@preload@one{\gladiusFontMono}%
  }%
  \directlua{gladius_draw.seal_sandbox()}%
  \let\directlua\relax
  \let\latelua\relax
  \let\luaescapestring\relax
  \let\input\relax
  \let\@@input\relax
  \let\@input\relax
  \let\@iinput\relax
  \let\include\relax
  \renewcommand{\InputIfFileExists}[3]{}%
  \renewcommand{\IfFileExists}[3]{}%
  \let\openin\relax
  \let\openout\relax
  \let\read\relax
  \let\readline\relax
  % Seal expl3 saved primitive aliases and file/Lua wrappers.
  \gladius@seal@cs{tex_input:D}%
  \gladius@seal@cs{tex_openin:D}%
  \gladius@seal@cs{tex_openout:D}%
  \gladius@seal@cs{tex_read:D}%
  \gladius@seal@cs{tex_readline:D}%
  \gladius@seal@cs{tex_directlua:D}%
  \gladius@seal@cs{tex_latelua:D}%
  \gladius@seal@cs{tex_luaescapestring:D}%
  \gladius@seal@cs{tex_primitive:D}%
  \gladius@seal@cs{lua_now:n}%
  \gladius@seal@cs{lua_now:e}%
  \gladius@seal@cs{lua_now:x}%
  \gladius@seal@cs{lua_shipout:n}%
  \gladius@seal@cs{lua_shipout:e}%
  \gladius@seal@cs{lua_shipout_e:n}%
  \gladius@seal@cs{file_input:n}%
  \gladius@seal@cs{file_input:V}%
  \gladius@seal@cs{file_if_exist_input:n}%
  \gladius@seal@cs{file_if_exist_input:nF}%
  \gladius@seal@cs{ior_open:Nn}%
  \gladius@seal@cs{ior_str_get:NN}%
  \gladius@seal@cs{ior_get:NN}%
  \gladius@seal@cs{ior_shell_open:Nn}%
  \gladius@seal@cs{iow_open:Nn}%
}

% --- Layout & Ornament Macros ---

% Heraldic header bar: \gladiusPageHeader{Title}{Subtitle}{LensBadge}{PageLabel}
\newcommand{\gladiusPageHeader}[4]{%
  \noindent
  \begin{minipage}[t]{\textwidth}
    \begin{tabularx}{\textwidth}{@{}X r@{}}
      {\gladiusFontHero\bfseries\color{GladiusInk} #1} &
      \colorbox{GladiusBand}{\sffamily\gladiusFontCaption\bfseries\color{GladiusGoldDark}\ #3\ }%
      \hspace{3pt}%
      \colorbox{GladiusGoldDark}{\sffamily\gladiusFontCaption\bfseries\color{GladiusCardBg}\ #4\ } \\[2pt]
      {\sffamily\gladiusFontTable\color{GladiusMuted} #2} &
      {\sffamily\gladiusFontMicro\color{GladiusMuted} Gladius Folio} \\
    \end{tabularx}
    \vspace{2pt}
    \noindent\begin{picture}(550,7)\setlength{\unitlength}{1pt}%
      \put(0,0){\luafunction9004 550\relax}%
    \end{picture}%
  \end{minipage}\par\vspace{4pt}%
}

% Card section title banner inside a minipage of width #1 (in pt):
% \gladiusCardHeader{width_pt}{Title}
\newcommand{\gladiusCardHeader}[2]{%
  \noindent
  \setlength{\unitlength}{1pt}%
  \begin{picture}(#1,16)%
    \put(0,0){\luafunction9006 #1 16\relax}%
    \put(14,5){\makebox(0,0)[l]{\sffamily\gladiusFontCaption\bfseries\color{GladiusInk}\MakeUppercase{#2}}}%
  \end{picture}\par\vspace{2.5pt}%
}

% Ruled Art-Deco panel container:
% \begin{gladiusPanel}{width_pt}{Title} ... \end{gladiusPanel}
\newenvironment{gladiusPanel}[2]{%
  \begin{minipage}[t]{#1pt}%
    \gladiusCardHeader{#1}{#2}%
    \sffamily\gladiusFontTable\color{GladiusInk}%
}{%
  \end{minipage}%
}

% [Domain Suppressed] watermark notice box:
% \gladiusSuppressedNotice{width_pt}{DomainName}{ReasonsText}
\newcommand{\gladiusSuppressedNotice}[3]{%
  \noindent
  \setlength{\unitlength}{1pt}%
  \begin{picture}(#1,42)%
    \put(0,0){\luafunction9007 #1 42\relax}%
    \put(8,29){\makebox(0,0)[l]{\sffamily\gladiusFontCaption\bfseries\color{GladiusAlert}{[}Domain Suppressed{]} — #2}}%
    \put(8,15){\parbox[t]{\dimexpr #1pt - 16pt\relax}{\sffamily\gladiusFontCaption\color{GladiusInk}#3}}%
  \end{picture}\par\vspace{3pt}%
}

% Inline badge chip: \gladiusBadge{Text}
\newcommand{\gladiusBadge}[1]{%
  \colorbox{GladiusBand}{\sffamily\gladiusFontMicro\bfseries\color{GladiusArcane}\ #1\ }%
}

% Inline vector spell-slot / resource pips: \gladiusSlotPips{total}{filled}
\newcommand{\gladiusSlotPips}[2]{%
  \ifnum#1>0
    \begingroup
    \setlength{\unitlength}{1pt}%
    \count0=#1\relax
    \ifnum\count0>10 \count0=10 \fi
    \dimen0=\dimexpr 8.2pt * \count0\relax
    \begin{picture}(\strip@pt\dimen0,7)%
      \put(0,0){\luafunction9005 #1 #2\relax}%
    \end{picture}%
    \ifnum#1>10 {\sffamily\gladiusFontMicro\color{GladiusMuted} (#2/#1)}\fi
    \endgroup
  \else
    {\sffamily\gladiusFontCaption\color{GladiusMuted} —}%
  \fi
}

% Page 1: 6-Medallion Orbital Ability Arc + Bezier-clipped portrait frame.
\newcommand{\gladius@ab@lbl@i}{STR}\newcommand{\gladius@ab@mod@i}{+0}\newcommand{\gladius@ab@scr@i}{10}
\newcommand{\gladius@ab@lbl@ii}{DEX}\newcommand{\gladius@ab@mod@ii}{+0}\newcommand{\gladius@ab@scr@ii}{10}
\newcommand{\gladius@ab@lbl@iii}{CON}\newcommand{\gladius@ab@mod@iii}{+0}\newcommand{\gladius@ab@scr@iii}{10}
\newcommand{\gladius@ab@lbl@iv}{INT}\newcommand{\gladius@ab@mod@iv}{+0}\newcommand{\gladius@ab@scr@iv}{10}
\newcommand{\gladius@ab@lbl@v}{WIS}\newcommand{\gladius@ab@mod@v}{+0}\newcommand{\gladius@ab@scr@v}{10}
\newcommand{\gladius@ab@lbl@vi}{CHA}\newcommand{\gladius@ab@mod@vi}{+0}\newcommand{\gladius@ab@scr@vi}{10}

\newcommand{\gladiusSetAbility}[4]{%
  \expandafter\renewcommand\csname gladius@ab@lbl@#1\endcsname{#2}%
  \expandafter\renewcommand\csname gladius@ab@mod@#1\endcsname{#3}%
  \expandafter\renewcommand\csname gladius@ab@scr@#1\endcsname{#4}%
}

\newcommand{\gladius@place@medallion}[5]{%
  \put(#1,#2){%
    \begin{picture}(0,0)%
      \put(0,11){\makebox(0,0){\sffamily\gladiusFontMicro\bfseries\color{GladiusGoldDark}#3}}%
      \put(0,-1){\makebox(0,0){\gladiusFontNum\bfseries\color{GladiusInk}#4}}%
      \put(0,-19){\makebox(0,0){\sffamily\gladiusFontCaption\bfseries\color{GladiusInk}#5}}%
    \end{picture}%
  }%
}

\newcommand{\gladiusRenderOrbitalArc}[2]{%
  \noindent
  \setlength{\unitlength}{1pt}%
  \begin{picture}(216,174)%
    \put(0,0){\luafunction9002}%
    % Portrait monogram + nameplate
    \put(108,74){\makebox(0,0){\gladiusFontMono\bfseries\color{GladiusGoldDark}#1}}%
    \put(108,20){\makebox(0,0){\sffamily\gladiusFontCaption\bfseries\color{GladiusInk}#2}}%
    % Six orbital medallions (exact cos/sin coordinates matching gladius-draw.lua)
    \gladius@place@medallion{34.6}{54.3}{\gladius@ab@lbl@i}{\gladius@ab@mod@i}{\gladius@ab@scr@i}%
    \gladius@place@medallion{40.3}{108.5}{\gladius@ab@lbl@ii}{\gladius@ab@mod@ii}{\gladius@ab@scr@ii}%
    \gladius@place@medallion{80.8}{145.0}{\gladius@ab@lbl@iii}{\gladius@ab@mod@iii}{\gladius@ab@scr@iii}%
    \gladius@place@medallion{135.2}{145.0}{\gladius@ab@lbl@iv}{\gladius@ab@mod@iv}{\gladius@ab@scr@iv}%
    \gladius@place@medallion{175.7}{108.5}{\gladius@ab@lbl@v}{\gladius@ab@mod@v}{\gladius@ab@scr@v}%
    \gladius@place@medallion{181.4}{54.3}{\gladius@ab@lbl@vi}{\gladius@ab@mod@vi}{\gladius@ab@scr@vi}%
  \end{picture}\par%
}

% Page 1: Initiative / Heater-Shield AC / Speed Triptych.
% \gladiusRenderTriptych{Init}{AC}{TouchFF}{Speed}{SpeedSub}
\newcommand{\gladiusRenderTriptych}[5]{%
  \noindent
  \setlength{\unitlength}{1pt}%
  \begin{picture}(216,74)%
    \put(0,0){\luafunction9003}%
    % Left wing: Initiative
    \put(36,53.5){\makebox(0,0){\sffamily\gladiusFontMicro\bfseries\color{GladiusGoldDark}INITIATIVE}}%
    \put(36,30){\makebox(0,0){\gladiusFontHero\bfseries\color{GladiusInk}#1}}%
    % Center Heater Shield: Armor Class
    \put(108,56){\makebox(0,0){\sffamily\gladiusFontMicro\bfseries\color{GladiusGoldDark}ARMOR CLASS}}%
    \put(108,37){\makebox(0,0){\gladiusFontHero\bfseries\color{GladiusInk}#2}}%
    \put(108,19){\makebox(0,0){\sffamily\gladiusFontMicro\color{GladiusMuted}#3}}%
    % Right wing: Speed
    \put(180,53.5){\makebox(0,0){\sffamily\gladiusFontMicro\bfseries\color{GladiusGoldDark}SPEED}}%
    \put(180,33){\makebox(0,0){\gladiusFontNum\bfseries\color{GladiusInk}#4}}%
    \put(180,19){\makebox(0,0){\sffamily\gladiusFontMicro\color{GladiusMuted}#5}}%
  \end{picture}\par%
}

% Compact horizontal section divider inside a column:
\newcommand{\gladiusRule}[1]{%
  \par\vspace{2pt}\noindent
  \setlength{\unitlength}{1pt}%
  \begin{picture}(#1,7)%
    \put(0,0){\luafunction9004 #1\relax}%
  \end{picture}\par\vspace{2pt}%
}
