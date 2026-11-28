// Languages. English is the page itself (read from the HTML, so it works without JavaScript);
// French, Spanish and Korean replace it. Order: ?lang= in the address, then the visitor's saved
// choice, then the browser's language, which is only offered, never forced.
(() => {
  "use strict";
  document.documentElement.classList.add("js");

  const T = {
    fr: {
      "meta.title": "Swab : libérez de l'espace sur votre Mac, sans risque",
      "meta.desc": "Swab vit dans la barre des menus de votre Mac, montre ce qui prend de la place et ne supprime que ce que vous cochez, après confirmation. Gratuit et open source.",
      "meta.locale": "fr_FR",
      "skip": "Aller au contenu",
      "nav.safe": "Sécurité",
      "nav.cleans": "Ce qu'il nettoie",
      "nav.install": "Installer",
      "cta.download": "Télécharger pour Mac",
      "hero.title": "Faites de la place sur votre Mac. Seul ce que vous cochez s'en va.",
      "hero.lede": "Swab se loge dans la barre des menus, montre ce qui encombre le disque et ce qui peut partir sans risque, et ne supprime que ce que vous cochez.",
      "hero.meta": "Gratuit et open source · macOS 11 ou plus récent · puce Apple",
      "demo.hint": "Essayez : cliquez sur Swab dans la barre des menus",
      "demo.noscript": "La démo a besoin de JavaScript. Tout le reste de la page fonctionne sans.",
      "demo.note": "Une démo sur des fichiers inventés, qui tourne dans cette page. Rien n'est lu ni touché sur votre Mac. L'app est en anglais.",
      "demo.keys": "Clavier : <kbd>↑</kbd> <kbd>↓</kbd> pour se déplacer, <kbd>Espace</kbd> pour cocher, <kbd>→</kbd> pour ouvrir, <kbd>⌘⌫</kbd> pour nettoyer, <kbd>Échap</kbd> pour fermer.",
      "demo.reset": "Recommencer la démo",
      "demo.panel": "Panneau de Swab (exemple)",
      "story.title": "Comment ça se passe",
      "story.1.t": "Le disque se remplit",
      "story.1.p": "Caches, journaux et vieux installeurs s'accumulent sans bruit. Swab affiche l'espace libre dans la barre des menus : vous le voyez venir.",
      "story.2.t": "Swab montre ce qui peut partir",
      "story.2.p": "Un clic : ce qui peut partir, et d'où, en une phrase. L'analyse ne fait que lire.",
      "story.3.t": "Vous choisissez",
      "story.3.p": "Ce qui revient tout seul est coché, vos propres fichiers ne le sont pas. Décochez ce que vous voulez garder.",
      "story.4.t": "L'espace revient",
      "story.4.p": "Une confirmation, un nettoyage que vous pouvez arrêter, puis l'espace libre tel que macOS lui-même le compte.",
      "safe.title": "Prudent par conception",
      "safe.lede": "Un outil qui supprime des fichiers doit mériter votre confiance. Ces quatre règles sont inscrites dans Swab, et chacune est vérifiée par un test.",
      "safe.1.t": "Rien ne part sans votre accord",
      "safe.1.p": "Entrée et Échap annulent. Seul un clic sur Clean Up, ou ⌘⌫, supprime ce qui est coché.",
      "safe.2.t": "Les apps ouvertes sont épargnées",
      "safe.2.p": "Les fichiers d'une app en cours d'utilisation restent verrouillés, et la ligne dit pourquoi. Swab ne quitte jamais rien à votre place.",
      "safe.3.t": "Vos fichiers vont à la Corbeille",
      "safe.3.p": "Les caches sont supprimés pour de bon. Ce que vous avez créé ou téléchargé part à la Corbeille, d'où vous pouvez le récupérer.",
      "safe.4.t": "Des tailles honnêtes",
      "safe.4.p": "Un fichier partagé par un lien physique ou un clone APFS ne compte que si sa suppression libère de la place, et le résultat est comparé à la mesure de macOS.",
      "cleans.title": "Ce que Swab nettoie",
      "cleans.lede": "Une liste fixe d'emplacements, la même sur tous les Mac. Rien en dehors, jamais les dossiers eux-mêmes, jamais en suivant un lien symbolique.",
      "c.temp.t": "Fichiers temporaires des apps",
      "c.temp.p": "Les caches que les apps gardent dans votre Bibliothèque. Ils se recréent d'eux-mêmes quand il le faut.",
      "c.logs.t": "Journaux et rapports de plantage",
      "c.logs.p": "Les journaux écrits par les apps et par macOS quand quelque chose se passe mal.",
      "c.xcode.t": "Fichiers de compilation Xcode",
      "c.xcode.p": "DerivedData, fichiers de prise en charge des appareils et caches des simulateurs. Xcode les reconstruit.",
      "c.dev.t": "Téléchargements de développement",
      "c.dev.p": "Les caches de paquets de npm, Yarn, pnpm, Bun, pip, Homebrew, CocoaPods, Gradle et Cargo. Vidés ; les dossiers restent.",
      "c.trash.t": "Corbeille",
      "c.trash.p": "Ce qui est déjà dans la Corbeille. Décochée tant que vous n'y avez pas jeté un œil.",
      "c.arch.t": "Builds Xcode archivés",
      "c.arch.p": "Les archives des apps que vous avez compilées. Décochés tant que vous ne les avez pas regardés.",
      "c.inst.t": "Vieux installeurs",
      "c.inst.p": "Les fichiers .dmg, .pkg et .zip de Téléchargements auxquels vous n'avez pas touché depuis 30 jours. Décochés tant que vous ne les avez pas regardés.",
      "fate.delete": "Supprimé pour de bon",
      "fate.trash": "À la Corbeille",
      "cleans.never": "Swab n'a pas de mode automatique et ne désinstalle pas d'apps. Il montre aussi, en lecture seule, les cinq apps qui consomment le plus de mémoire ou de processeur.",
      "install.title": "Obtenir Swab",
      "install.req": "macOS 11 Big Sur ou plus récent, sur un Mac à puce Apple. Gratuit.",
      "install.steps.t": "L'installer",
      "install.s1": "Ouvrez le <code>.dmg</code> et glissez Swab dans Applications.",
      "install.s2": "La première fois, macOS dit qu'il ne peut pas vérifier l'app : Swab n'est pas notarisé par Apple, ce qui demande un compte développeur payant. Ouvrez <b>Réglages Système ▸ Confidentialité et sécurité</b> et cliquez sur <b>Ouvrir quand même</b>. Dans un terminal, <code>xattr -dr com.apple.quarantine /Applications/Swab.app</code> revient au même.",
      "install.s3": "Swab n'a pas d'icône dans le Dock : cherchez-le dans la barre des menus, à côté de l'espace libre. Son panneau s'ouvre tout de suite.",
      "install.s4": "Pour nettoyer aussi la Corbeille, macOS demande l'accès complet au disque. Swab explique comment, en une ligne, quand il en a besoin.",
      "open.title": "Gratuit et open source",
      "open.p": "Swab est écrit en Rust avec GPUI, sous licence MIT ou Apache-2.0, au choix. Pas de compte, pas de télémétrie : lisez le code, compilez-le vous-même ou proposez un correctif.",
      "open.cta": "Voir le code sur GitHub",
      "footer.fine": "L'interface de Swab est en anglais pour l'instant. Icônes des catégories : <a href=\"https://lucide.dev\">Lucide</a> (<a href=\"LICENSE-LUCIDE.txt\">ISC</a>). Mac et macOS sont des marques d'Apple Inc. ; Swab n'est pas affilié à Apple.",
      "offer.text": "Cette page existe en français.",
      "offer.yes": "Lire en français",
      "offer.no": "Fermer",
      "mock.mon": "Lundi",
      "mock.thu": "Jeudi",
      "mock.today": "Aujourd'hui",
      "foot.title": "Léger pour votre Mac",
      "foot.lede": "Swab attend dans la barre des menus sans se faire remarquer. Panneau fermé, il relit l'espace libre une fois par minute, et rien d'autre.",
      "foot.closed": "Panneau fermé",
      "foot.open": "Panneau ouvert",
      "foot.closed.cpu": "0,03 %",
      "foot.open.cpu": "0,95 %",
      "foot.cpu": "de processeur",
      "foot.closed.mem": "de mémoire, 37 Mo au plus",
      "foot.open.mem": "de mémoire en moyenne",
      "foot.how": "Moyennes sur 5 minutes, sur un MacBook Pro à puce Apple, build release.",
    },

    es: {
      "meta.title": "Swab: libera espacio en tu Mac, sin riesgos",
      "meta.desc": "Swab vive en la barra de menús de tu Mac, te muestra qué ocupa espacio y solo borra lo que marques, después de que lo confirmes. Gratis y de código abierto.",
      "meta.locale": "es_ES",
      "skip": "Ir al contenido",
      "nav.safe": "Seguridad",
      "nav.cleans": "Qué limpia",
      "nav.install": "Instalar",
      "cta.download": "Descargar para Mac",
      "hero.title": "Haz sitio en tu Mac. Solo se va lo que marques.",
      "hero.lede": "Swab se queda en la barra de menús, te enseña qué llena el disco y qué puede irse sin riesgo, y solo borra lo que marques.",
      "hero.meta": "Gratis y de código abierto · macOS 11 o posterior · chip de Apple",
      "demo.hint": "Pruébalo: haz clic en Swab, en la barra de menús",
      "demo.noscript": "La demo necesita JavaScript. El resto de la página funciona sin él.",
      "demo.note": "Una demo con archivos inventados que funciona dentro de esta página. No lee ni toca nada de tu Mac. La app está en inglés.",
      "demo.keys": "Teclado: <kbd>↑</kbd> <kbd>↓</kbd> para moverte, <kbd>Espacio</kbd> para marcar, <kbd>→</kbd> para abrir, <kbd>⌘⌫</kbd> para limpiar, <kbd>Esc</kbd> para cerrar.",
      "demo.reset": "Empezar la demo de nuevo",
      "demo.panel": "Panel de Swab (ejemplo)",
      "story.title": "Así funciona",
      "story.1.t": "El disco se llena",
      "story.1.p": "Cachés, registros e instaladores viejos se acumulan sin avisar. Swab muestra el espacio libre en la barra de menús, para que lo veas venir.",
      "story.2.t": "Swab te enseña qué puede irse",
      "story.2.p": "Un clic: qué puede irse y de dónde, en una frase. El análisis solo lee.",
      "story.3.t": "Tú decides",
      "story.3.p": "Lo que vuelve a generarse solo viene marcado; tus propios archivos, no. Desmarca lo que quieras conservar.",
      "story.4.t": "Recuperas el espacio",
      "story.4.p": "Una confirmación, una limpieza que puedes detener y, al final, el espacio libre tal como lo cuenta el propio macOS.",
      "safe.title": "Prudente por diseño",
      "safe.lede": "Una herramienta que borra archivos tiene que ganarse tu confianza. Estas cuatro reglas forman parte de Swab, y cada una se comprueba con una prueba automática.",
      "safe.1.t": "Nada se va sin tu permiso",
      "safe.1.p": "Intro y Esc cancelan. Solo un clic en Clean Up, o ⌘⌫, borra lo que está marcado.",
      "safe.2.t": "Las apps abiertas no se tocan",
      "safe.2.p": "Los archivos de una app en uso quedan bloqueados, y la fila explica por qué. Swab nunca cierra nada por ti.",
      "safe.3.t": "Tus archivos van a la Papelera",
      "safe.3.p": "Las cachés se borran para siempre. Lo que creaste o descargaste va a la Papelera, desde donde puedes recuperarlo.",
      "safe.4.t": "Tamaños honestos",
      "safe.4.p": "Un archivo compartido mediante un enlace físico o un clon de APFS solo cuenta si borrarlo libera espacio, y el resultado se compara con lo que mide macOS.",
      "cleans.title": "Qué limpia Swab",
      "cleans.lede": "Una lista fija de ubicaciones, la misma en todos los Mac. Nada fuera de ellas, nunca las carpetas en sí y nunca a través de un enlace simbólico.",
      "c.temp.t": "Archivos temporales de las apps",
      "c.temp.p": "Las cachés que las apps guardan en tu Biblioteca. Vuelven a crearse solas cuando hace falta.",
      "c.logs.t": "Registros e informes de fallos",
      "c.logs.p": "Registros que escriben las apps y macOS cuando algo sale mal.",
      "c.xcode.t": "Archivos de compilación de Xcode",
      "c.xcode.p": "DerivedData, archivos de compatibilidad de dispositivos y cachés de simuladores. Xcode los vuelve a generar.",
      "c.dev.t": "Descargas de desarrollo",
      "c.dev.p": "Las cachés de paquetes de npm, Yarn, pnpm, Bun, pip, Homebrew, CocoaPods, Gradle y Cargo. Se vacían; las carpetas se quedan.",
      "c.trash.t": "Papelera",
      "c.trash.p": "Lo que ya está en la Papelera. Sin marcar hasta que le eches un vistazo.",
      "c.arch.t": "Compilaciones de Xcode archivadas",
      "c.arch.p": "Archivos de las apps que has compilado. Sin marcar hasta que les eches un vistazo.",
      "c.inst.t": "Instaladores viejos",
      "c.inst.p": "Archivos .dmg, .pkg y .zip de Descargas que llevan 30 días sin tocarse. Sin marcar hasta que les eches un vistazo.",
      "fate.delete": "Se borra para siempre",
      "fate.trash": "A la Papelera",
      "cleans.never": "Swab no tiene modo automático ni desinstala apps. También muestra, solo para consultar, las cinco apps que más memoria o CPU usan.",
      "install.title": "Consigue Swab",
      "install.req": "macOS 11 Big Sur o posterior, en un Mac con chip de Apple. Gratis.",
      "install.steps.t": "Instalación",
      "install.s1": "Abre el <code>.dmg</code> y arrastra Swab a Aplicaciones.",
      "install.s2": "La primera vez, macOS dice que no puede verificar la app: Swab no está notarizada por Apple, porque eso exige una cuenta de desarrollador de pago. Abre <b>Ajustes del Sistema ▸ Privacidad y seguridad</b> y haz clic en <b>Abrir igualmente</b>. En un terminal, <code>xattr -dr com.apple.quarantine /Applications/Swab.app</code> hace lo mismo.",
      "install.s3": "Swab no tiene icono en el Dock: búscalo en la barra de menús, junto al espacio libre. Su panel se abre al momento.",
      "install.s4": "Para limpiar también la Papelera, macOS pide acceso total al disco. Swab te explica cómo darlo, en una línea, cuando lo necesita.",
      "open.title": "Gratis y de código abierto",
      "open.p": "Swab está escrito en Rust con GPUI, con licencia MIT o Apache-2.0, a tu elección. Sin cuenta y sin telemetría: lee el código, compílalo tú o envía una corrección.",
      "open.cta": "Ver el código en GitHub",
      "footer.fine": "Por ahora, la interfaz de Swab está en inglés. Iconos de categorías: <a href=\"https://lucide.dev\">Lucide</a> (<a href=\"LICENSE-LUCIDE.txt\">ISC</a>). Mac y macOS son marcas de Apple Inc.; Swab no está afiliado a Apple.",
      "offer.text": "Esta página está disponible en español.",
      "offer.yes": "Leer en español",
      "offer.no": "Cerrar",
      "mock.mon": "Lunes",
      "mock.thu": "Jueves",
      "mock.today": "Hoy",
      "foot.title": "Ligero para tu Mac",
      "foot.lede": "Swab espera en la barra de menús sin estorbar. Con el panel cerrado, solo vuelve a leer el espacio libre una vez por minuto.",
      "foot.closed": "Panel cerrado",
      "foot.open": "Panel abierto",
      "foot.closed.cpu": "0,03 %",
      "foot.open.cpu": "0,95 %",
      "foot.cpu": "de CPU",
      "foot.closed.mem": "de memoria, 37 MB como máximo",
      "foot.open.mem": "de memoria de media",
      "foot.how": "Medias de 5 minutos en un MacBook Pro con chip de Apple, compilación release.",
    },

    ko: {
      "meta.title": "Swab: Mac 저장 공간을 안전하게 확보하세요",
      "meta.desc": "Swab은 Mac 메뉴 막대에 머물며 무엇이 공간을 차지하는지 보여 주고, 확인을 거친 뒤 체크한 항목만 지웁니다. 무료 오픈 소스입니다.",
      "meta.locale": "ko_KR",
      "skip": "본문으로 건너뛰기",
      "nav.safe": "안전",
      "nav.cleans": "정리 대상",
      "nav.install": "설치",
      "cta.download": "Mac용 다운로드",
      "hero.title": "Mac의 공간을 되찾으세요. 지우는 건 체크한 것뿐입니다.",
      "hero.lede": "Swab은 메뉴 막대에 자리 잡고, 디스크를 무엇이 채우고 있는지, 무엇을 안전하게 지울 수 있는지 보여 줍니다. 지우는 건 체크한 항목뿐입니다.",
      "hero.meta": "무료 오픈 소스 · macOS 11 이상 · Apple 실리콘",
      "demo.hint": "직접 해 보세요: 메뉴 막대의 Swab을 클릭하세요",
      "demo.noscript": "데모를 보려면 JavaScript가 필요합니다. 나머지 내용은 JavaScript 없이도 볼 수 있습니다.",
      "demo.note": "가상의 파일로 이 페이지 안에서만 돌아가는 데모입니다. Mac의 어떤 파일도 읽거나 건드리지 않습니다. 앱은 영어로 되어 있습니다.",
      "demo.keys": "키보드: <kbd>↑</kbd> <kbd>↓</kbd> 이동, <kbd>Space</kbd> 체크, <kbd>→</kbd> 펼치기, <kbd>⌘⌫</kbd> 정리, <kbd>Esc</kbd> 닫기.",
      "demo.reset": "데모 처음부터 다시",
      "demo.panel": "Swab 패널 (예시)",
      "story.title": "이렇게 진행됩니다",
      "story.1.t": "디스크가 차오릅니다",
      "story.1.p": "캐시, 로그, 오래된 설치 파일이 조용히 쌓입니다. Swab은 메뉴 막대에 남은 공간을 표시해 미리 알아챌 수 있게 합니다.",
      "story.2.t": "지울 수 있는 것을 보여 줍니다",
      "story.2.p": "한 번 클릭하면 지울 수 있는 용량과 그 출처를 한 문장으로 알려 줍니다. 검사는 읽기만 합니다.",
      "story.3.t": "직접 고릅니다",
      "story.3.p": "저절로 다시 생기는 것은 미리 체크되고, 내 파일은 체크되지 않습니다. 남기고 싶은 것은 체크를 해제하세요.",
      "story.4.t": "공간이 돌아옵니다",
      "story.4.p": "한 번 확인하면 언제든 멈출 수 있는 정리가 진행되고, 끝나면 macOS가 직접 계산한 여유 공간을 보여 줍니다.",
      "safe.title": "처음부터 신중하게",
      "safe.lede": "파일을 지우는 도구라면 믿을 수 있어야 합니다. 아래 네 가지 원칙은 Swab에 들어 있고, 각각 테스트로 확인합니다.",
      "safe.1.t": "동의 없이는 아무것도 지우지 않습니다",
      "safe.1.p": "Return과 Esc는 취소입니다. Clean Up을 클릭하거나 ⌘⌫를 눌러야만 체크한 항목을 지웁니다.",
      "safe.2.t": "열려 있는 앱은 건드리지 않습니다",
      "safe.2.p": "실행 중인 앱의 파일은 잠겨 있고, 그 이유가 표시됩니다. Swab이 대신 앱을 종료하는 일은 없습니다.",
      "safe.3.t": "내 파일은 휴지통으로",
      "safe.3.p": "캐시는 완전히 지웁니다. 직접 만들거나 받은 것은 휴지통으로 보내므로 되살릴 수 있습니다.",
      "safe.4.t": "정직한 용량",
      "safe.4.p": "하드 링크나 APFS 복제로 공간을 나누는 파일은 지웠을 때 실제로 공간이 생길 때만 세고, 결과는 macOS의 측정값과 비교합니다.",
      "cleans.title": "Swab이 정리하는 것",
      "cleans.lede": "어느 Mac에서나 같은, 정해진 위치 목록입니다. 그 밖의 것은 건드리지 않고, 폴더 자체는 지우지 않으며, 심볼릭 링크는 따라가지 않습니다.",
      "c.temp.t": "앱 임시 파일",
      "c.temp.p": "앱이 라이브러리 폴더에 남기는 캐시입니다. 필요하면 저절로 다시 만들어집니다.",
      "c.logs.t": "활동 기록과 충돌 보고서",
      "c.logs.p": "문제가 생겼을 때 앱과 macOS가 남기는 로그입니다.",
      "c.xcode.t": "Xcode 빌드 파일",
      "c.xcode.p": "DerivedData, 기기 지원 파일, 시뮬레이터 캐시입니다. Xcode가 다시 만듭니다.",
      "c.dev.t": "개발 도구 다운로드",
      "c.dev.p": "npm, Yarn, pnpm, Bun, pip, Homebrew, CocoaPods, Gradle, Cargo의 패키지 캐시입니다. 내용만 비우고 폴더는 남깁니다.",
      "c.trash.t": "휴지통",
      "c.trash.p": "이미 휴지통에 있는 것들입니다. 직접 확인하기 전까지는 체크되지 않습니다.",
      "c.arch.t": "보관된 Xcode 빌드",
      "c.arch.p": "직접 빌드한 앱의 아카이브입니다. 직접 확인하기 전까지는 체크되지 않습니다.",
      "c.inst.t": "오래된 설치 파일",
      "c.inst.p": "다운로드 폴더에서 30일 동안 손대지 않은 .dmg, .pkg, .zip 파일입니다. 직접 확인하기 전까지는 체크되지 않습니다.",
      "fate.delete": "완전히 삭제",
      "fate.trash": "휴지통으로",
      "cleans.never": "Swab에는 자동 모드가 없고, 앱을 제거하지도 않습니다. 메모리나 CPU를 가장 많이 쓰는 앱 다섯 개를 보여 주기만 합니다.",
      "install.title": "Swab 받기",
      "install.req": "Apple 실리콘 Mac, macOS 11 Big Sur 이상. 무료입니다.",
      "install.steps.t": "설치 방법",
      "install.s1": "<code>.dmg</code>를 열고 Swab을 응용 프로그램 폴더로 드래그하세요.",
      "install.s2": "처음 열 때 macOS가 앱을 확인할 수 없다고 알립니다. Swab은 유료 개발자 계정이 필요한 Apple 공증을 받지 않았기 때문입니다. <b>시스템 설정 ▸ 개인정보 보호 및 보안</b>에서 <b>그래도 열기</b>를 클릭하세요. 터미널에서 <code>xattr -dr com.apple.quarantine /Applications/Swab.app</code>를 실행해도 됩니다.",
      "install.s3": "Swab은 Dock에 아이콘이 없습니다. 메뉴 막대에서 여유 공간 옆을 보세요. 패널이 바로 열립니다.",
      "install.s4": "휴지통까지 정리하려면 macOS에서 전체 디스크 접근 권한이 필요합니다. 필요할 때 Swab이 방법을 한 줄로 알려 줍니다.",
      "open.title": "무료 오픈 소스",
      "open.p": "Swab은 Rust와 GPUI로 만들었고, MIT 또는 Apache-2.0 라이선스 중 원하는 쪽을 따릅니다. 계정도, 원격 수집도 없습니다. 코드를 읽어 보고, 직접 빌드하거나 수정 사항을 보내 주세요.",
      "open.cta": "GitHub에서 코드 보기",
      "footer.fine": "Swab의 화면은 아직 영어로만 제공됩니다. 카테고리 아이콘: <a href=\"https://lucide.dev\">Lucide</a> (<a href=\"LICENSE-LUCIDE.txt\">ISC</a>). Mac과 macOS는 Apple Inc.의 상표이며, Swab은 Apple과 관련이 없습니다.",
      "offer.text": "이 페이지는 한국어로도 볼 수 있습니다.",
      "offer.yes": "한국어로 보기",
      "offer.no": "닫기",
      "mock.mon": "월요일",
      "mock.thu": "목요일",
      "mock.today": "오늘",
      "foot.title": "Mac에 부담 없이",
      "foot.lede": "Swab은 메뉴 막대에서 조용히 기다립니다. 패널을 닫아 두면 1분에 한 번 여유 공간을 읽을 뿐, 다른 일은 하지 않습니다.",
      "foot.closed": "패널을 닫았을 때",
      "foot.open": "패널을 열었을 때",
      "foot.closed.cpu": "0.03%",
      "foot.open.cpu": "0.95%",
      "foot.cpu": "CPU",
      "foot.closed.mem": "메모리, 최대 37MB",
      "foot.open.mem": "메모리 (평균)",
      "foot.how": "Apple 실리콘 MacBook Pro에서 release 빌드로 5분 동안 측정한 평균입니다.",
    },
  };

  const LANGS = ["en", "fr", "es", "ko"];
  const KEY = "swab-lang";
  const store = {
    get() { try { return localStorage.getItem(KEY); } catch { return null; } },
    set(v) { try { localStorage.setItem(KEY, v); } catch { /* private mode: not remembered */ } },
  };
  const meta = (sel) => document.querySelector(sel);

  function apply(lang) {
    const dict = T[lang];
    if (!dict) return;
    document.documentElement.lang = lang;
    document.title = dict["meta.title"];
    meta('meta[name="description"]').content = dict["meta.desc"];
    meta('meta[property="og:title"]').content = dict["meta.title"];
    meta('meta[property="og:description"]').content = dict["meta.desc"];
    meta('meta[property="og:locale"]').content = dict["meta.locale"];
    const url = lang === "en" ? "https://evanpluchart.github.io/swab/" : `https://evanpluchart.github.io/swab/?lang=${lang}`;
    meta('meta[property="og:url"]').content = url;
    meta('link[rel="canonical"]').href = url;
    for (const el of document.querySelectorAll("[data-i18n]")) if (dict[el.dataset.i18n]) el.textContent = dict[el.dataset.i18n];
    for (const el of document.querySelectorAll("[data-i18n-html]")) if (dict[el.dataset.i18nHtml]) el.innerHTML = dict[el.dataset.i18nHtml];
    for (const el of document.querySelectorAll("[data-i18n-aria]")) if (dict[el.dataset.i18nAria]) el.setAttribute("aria-label", dict[el.dataset.i18nAria]);
  }

  function current(lang) {
    for (const a of document.querySelectorAll(".langs a")) a.setAttribute("aria-current", String(a.dataset.lang === lang));
  }

  function offer(lang) {
    const dict = T[lang], box = document.getElementById("lang-offer");
    if (!dict || !box) return;
    box.lang = lang;
    document.getElementById("lang-offer-text").textContent = dict["offer.text"];
    const yes = document.getElementById("lang-offer-yes");
    yes.textContent = dict["offer.yes"];
    document.getElementById("lang-offer-no-label").textContent = dict["offer.no"];
    yes.addEventListener("click", () => { store.set(lang); apply(lang); current(lang); box.hidden = true; });
    document.getElementById("lang-offer-no").addEventListener("click", () => { store.set("en"); box.hidden = true; });
    box.hidden = false;
  }

  const param = new URLSearchParams(location.search).get("lang");
  let lang = LANGS.includes(param) ? param : null;
  if (lang) store.set(lang);
  else lang = LANGS.includes(store.get()) ? store.get() : null;

  if (lang && lang !== "en") apply(lang);
  current(lang || "en");
  if (!lang) {
    const wanted = (navigator.languages || [navigator.language || ""]).map((l) => l.slice(0, 2).toLowerCase()).find((l) => LANGS.includes(l));
    if (wanted && wanted !== "en") offer(wanted);
  }
  for (const a of document.querySelectorAll(".langs a")) a.addEventListener("click", () => store.set(a.dataset.lang));
})();
