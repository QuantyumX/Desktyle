//! Help texts, in Spanish and English.

pub type Doble = (&'static str, &'static str);

pub struct Explicado {
    pub nombre: &'static str,
    pub sirve: Doble,
    pub usa: &'static [Doble],
    pub ojo: Option<Doble>,
}

pub fn de(nombre: &str) -> Option<&'static Explicado> {
    TODO.iter().find(|e| e.nombre == nombre)
}

pub const TODO: &[Explicado] = &[
    Explicado {
        nombre: "Contenedores",
        sirve: (
            "Son cajas que agrupan los iconos de tu escritorio, por ejemplo una para juegos y otra para documentos. Tus archivos no cambian de carpeta: solo se ven ordenados.",
            "Boxes that group your desktop icons, for example one for games and one for documents. Your files stay in their folder: they are only shown in order.",
        ),
        usa: &[
            ("Muévelo arrastrando el título y cambia su tamaño desde los bordes.", "Move it by dragging the title and resize it from the edges."),
            ("Haz doble clic en el título para plegarlo y dejar solo el título a la vista.", "Double-click the title to fold it and leave only the title in view."),
            ("Para crear otro, haz clic derecho en cualquier contenedor y elige «Dibujar un contenedor nuevo».", "To make another, right-click any container and choose “Draw a new container”."),
            ("Arrastra un icono de un contenedor a otro para cambiarlo de sitio.", "Drag an icon from one container to another to move it."),
        ],
        ojo: None,
    },
    Explicado {
        nombre: "Orden automático",
        sirve: (
            "Cada contenedor puede recoger solo los archivos que le digas. Cuando aparece uno nuevo en el escritorio, va directo al suyo.",
            "Each container can collect the files you tell it to. When a new one appears on the desktop, it goes straight to its container.",
        ),
        usa: &[
            ("Elige el contenedor en la lista y marca las categorías que debe recoger, como imágenes o documentos.", "Pick the container from the list and mark the categories it should collect, such as images or documents."),
            ("Para algo más concreto, enciende «Elegir tipos de archivo»: marca Word, Excel, PowerPoint, TXT y otros, o añade los que falten.", "To be more specific, turn on “Choose file types”: tick Word, Excel, PowerPoint, TXT and others, or add any that are missing."),
            ("También puedes escribir palabras: «factura» recoge lo que lleve esa palabra en el nombre y «*.pdf», todos los PDF.", "You can also type words: “invoice” collects whatever has that word in its name and “*.pdf” every PDF."),
            ("Con una exclamación delante, como «!borrador», lo deja fuera.", "With an exclamation mark in front, as in “!draft”, it is left out."),
        ],
        ojo: Some(("Lo que coloques a mano manda: las reglas no lo mueven.", "What you place by hand wins: rules won't move it.")),
    },
    Explicado {
        nombre: "Carpeta en vivo",
        sirve: (
            "Enseña en el escritorio lo que hay dentro de una carpeta, como Descargas. Si algo entra o sale de la carpeta, el contenedor cambia solo.",
            "Shows on the desktop what is inside a folder, such as Downloads. When something enters or leaves the folder, the container updates by itself.",
        ),
        usa: &[
            ("Haz clic derecho en un contenedor, elige «Añadir una carpeta en vivo» y señala la carpeta.", "Right-click a container, choose “Add a live folder” and pick the folder."),
            ("Abre los archivos desde ahí, sin pasar por el Explorador.", "Open the files from there, without going through Explorer."),
        ],
        ojo: Some(("Es la carpeta de verdad: si sueltas un archivo dentro, se mueve allí. En el Explorador se deshace con Ctrl + Z.", "It is the real folder: if you drop a file in it, the file moves there. In Explorer you can undo it with Ctrl + Z.")),
    },
    Explicado {
        nombre: "Pestañas",
        sirve: (
            "Pone varios contenedores en el mismo sitio, como las pestañas de un navegador. Ocupan el espacio de uno solo.",
            "Puts several containers in the same place, like browser tabs. They take up the space of just one.",
        ),
        usa: &[
            ("Arrastra el título de un contenedor y suéltalo sobre el título de otro.", "Drag one container's title and drop it on another's."),
            ("Pulsa una pestaña para ver lo que tiene.", "Click a tab to see what it holds."),
            ("Para guardar algo en otra pestaña, arrástralo encima. Si esperas un momento, se abre.", "To put something in another tab, drag it on top. If you wait a moment, it opens."),
            ("Para separarla, arrastra la pestaña hacia fuera.", "To split it off, drag the tab outwards."),
        ],
        ojo: None,
    },
    Explicado {
        nombre: "Buscar",
        sirve: (
            "Encuentra algo dentro de un contenedor lleno. Mientras escribes, solo queda a la vista lo que coincide.",
            "Finds something inside a crowded container. As you type, only what matches stays in view.",
        ),
        usa: &[
            ("Pasa el ratón por el título y pulsa la lupa que aparece.", "Move the mouse over the title and click the magnifier that appears."),
            ("Escribe una parte del nombre.", "Type part of the name."),
            ("Pulsa Intro para abrir el primer resultado.", "Press Enter to open the first result."),
        ],
        ojo: Some(("En una carpeta en vivo busca también en las carpetas que tiene dentro.", "In a live folder it also searches the folders inside it.")),
    },
    Explicado {
        nombre: "Elegir varios",
        sirve: (
            "Sirve para mover muchos iconos de una vez en lugar de ir uno por uno.",
            "Lets you move many icons at once instead of one by one.",
        ),
        usa: &[
            ("Mantén pulsado el clic en un hueco del escritorio y arrastra un recuadro alrededor de los iconos. También entra en los contenedores.", "Hold the click on an empty spot of the desktop and drag a box around the icons. It reaches into containers too."),
            ("Para elegirlos sueltos, mantén Ctrl y haz clic en cada uno.", "To pick them one at a time, hold Ctrl and click each one."),
            ("Arrastra cualquiera de los elegidos y van todos juntos.", "Drag any of the selected ones and they all go together."),
        ],
        ojo: None,
    },
    Explicado {
        nombre: "Alinear todo",
        sirve: (
            "Deja el escritorio recto con un clic. Iguala los contenedores de tamaño parecido y hace que filas y columnas empiecen a la misma altura.",
            "Straightens the desktop in one click. It evens out containers of similar size and lines up the start of rows and columns.",
        ),
        usa: &[
            ("Pulsa «Alinear todo» en Comportamiento o con clic derecho en un contenedor.", "Press “Align everything” in Behavior or by right-clicking a container."),
            ("Enciende el imán para que, al mover un contenedor, se alinee solo con los demás.", "Turn on the magnet so a container lines up with the others as you move it."),
            ("En «Separación» decides cuánto hueco queda entre ellas.", "In “Spacing” you decide how much room is left between them."),
        ],
        ojo: Some(("Si no te gusta cómo queda, pulsa Ctrl + Z en Personalizar.", "If you don't like the result, press Ctrl + Z in Customize.")),
    },
    Explicado {
        nombre: "Aspecto",
        sirve: (
            "Cambia cómo se ven tus contenedores y widgets: tema, colores, transparencia, bordes y tipo de letra.",
            "Changes how your containers and widgets look: theme, colors, transparency, borders and font.",
        ),
        usa: &[
            ("«Color de realce» manda en todo el programa. Puede ser el que tú elijas, el de tu fondo de pantalla o el de Windows, y en estos dos cambia solo. Con el verde de fábrica, lo que pulsas o seleccionas sale en azul de Windows; se apaga ahí mismo.", "“Accent color” rules the whole program. It can be the one you choose, your wallpaper's or Windows', and these last two change by themselves. With the factory green, what you press or select shows in Windows blue; turn it off right there."),
            ("«Modo de Desktyle» pone oscuros o claros esta ventana y los menús. «Modo de Windows» cambia todo el equipo.", "“Desktyle mode” makes this window and the menus dark or light. “Windows mode” changes the whole computer."),
            ("«Tamaño general» cambia a la vez iconos, nombres y títulos. Con «Opacidad sin el ratón», los contenedores se atenúan hasta que te acercas.", "“Overall size” changes icons, names and titles at once. With “Opacity without the mouse”, containers dim until you get close."),
            ("En «Aspecto general», pulsa un tema para ponerlo en todo a la vez.", "In “General look”, click a theme to apply it everywhere at once."),
            ("El borde puede ser de un color, de dos o arcoíris, y moverse. Se para solo a pantalla completa y con el ahorro de batería.", "The border can have one color, two or a rainbow, and move. It stops by itself in full screen and with battery saver."),
            ("Los demás módulos lo llevan si eliges «De mis contenedores» en sus colores.", "The other modules use it if you choose “From my containers” in their colors."),
            ("«A juego con mi fondo» toma los colores de tu fondo de pantalla. Cada clic propone otra combinación.", "“Match my wallpaper” takes the colors of your wallpaper. Each click suggests another mix."),
            ("Para cambiar solo una, haz clic derecho en ella y elige «Personalizar».", "To change just one, right-click it and choose “Customize”."),
        ],
        ojo: Some(("Un contenedor con aspecto propio ya no sigue al general. «Volver al aspecto general» lo quita.", "A container with its own look no longer follows the general one. “Go back to the general look” removes it.")),
    },
    Explicado {
        nombre: "Escenas",
        sirve: (
            "Son varios escritorios en uno, como «Trabajo» y «Juegos». Al cambiar de escena se ven sus contenedores y se esconden los de las otras.",
            "Several desktops in one, like “Work” and “Games”. Switching scenes shows its containers and hides those of the others.",
        ),
        usa: &[
            ("Crea una escena y ponle nombre.", "Create a scene and give it a name."),
            ("Haz clic derecho en un contenedor y, en «Escena», elige en cuál sale.", "Right-click a container and, in “Scene”, choose which one it appears in."),
            ("Cambia de escena con Ctrl + Alt + E.", "Switch scenes with Ctrl + Alt + E."),
        ],
        ojo: Some(("Los contenedores sin escena se ven en todas.", "Containers without a scene show in all of them.")),
    },
    Explicado {
        nombre: "Modo privado",
        sirve: (
            "Tapa los iconos, los nombres y el correo para que nadie los vea cuando compartes la pantalla o tienes a alguien al lado.",
            "Covers icons, names and mail so nobody sees them when you share your screen or someone is next to you.",
        ),
        usa: &[
            ("Enciéndelo o apágalo con Ctrl + Alt + P.", "Turn it on or off with Ctrl + Alt + P."),
            ("Elige si tapa todo o solo los nombres, y si se destapa al pasar el ratón.", "Choose whether it covers everything or only names, and whether hovering uncovers it."),
            ("Con «Solo para los demás» tú lo ves todo, pero no sale al compartir ni en las capturas.", "With “Only for others” you see everything, but it doesn't show when sharing or in screenshots."),
        ],
        ojo: Some(("«Solo para los demás» depende de tu versión de Windows. Pruébalo antes de fiarte.", "“Only for others” depends on your Windows version. Try it before relying on it.")),
    },
    Explicado {
        nombre: "Reloj",
        sirve: (
            "Pone la hora en tu escritorio, en números, con agujas o escrita: «Son las tres y cuarto».",
            "Puts the time on your desktop, in numbers, with hands or written out: “It's quarter past three”.",
        ),
        usa: &[
            ("Añádelo con «Añadir otro widget».", "Add it with “Add another widget”."),
            ("Elige la forma, si salen los segundos y la fecha, y si usa 12 o 24 horas.", "Choose the shape, whether seconds and the date appear, and 12 or 24 hours."),
            ("Estíralo desde los bordes: el contenido se adapta al tamaño.", "Stretch it from the edges: the content adapts to the size."),
        ],
        ojo: None,
    },
    Explicado {
        nombre: "Calendario",
        sirve: (
            "Enseña el mes entero con el día de hoy marcado.",
            "Shows the whole month with today marked.",
        ),
        usa: &[
            ("Cambia de mes con las flechas o girando la rueda del ratón encima.", "Change month with the arrows or by turning the mouse wheel over it."),
            ("Si quieres, enseña los números de semana o empieza en domingo.", "If you like, show week numbers or start on Sunday."),
        ],
        ojo: Some(("Solo enseña fechas: no guarda citas ni recordatorios.", "It only shows dates: it doesn't keep events or reminders.")),
    },
    Explicado {
        nombre: "Música",
        sirve: (
            "Enseña la canción que suena, con su portada, sus botones y un dibujo que se mueve con la música.",
            "Shows the song that is playing, with its cover, its buttons and a drawing that moves with the music.",
        ),
        usa: &[
            ("Pon música en cualquier aplicación, como Spotify, YouTube, Metrolist o VLC, y aparece sola. No pide cuenta.", "Play music in any app, such as Spotify, YouTube, Metrolist or VLC, and it shows up by itself. No account needed."),
            ("Enciende «La de mi carpeta de música» para usar también tus canciones.", "Turn on “Music from my folder” to use your own songs too."),
            ("Elige una de las seis animaciones y ajusta la altura, el brillo y los colores.", "Pick one of the six animations and adjust height, brightness and colors."),
        ],
        ojo: Some(("No usa el micrófono. «Graves y agudos reales» lee lo que suena en el equipo, y algún antivirus puede avisar.", "It doesn't use the microphone. “Real bass and treble” reads what the computer plays, and some antivirus may warn you.")),
    },
    Explicado {
        nombre: "Monitoreo",
        sirve: (
            "Enseña cuánto están trabajando el procesador, la memoria, la tarjeta gráfica, el disco y la red. Ayuda a ver por qué el equipo va lento.",
            "Shows how hard the processor, memory, graphics card, disk and network are working. It helps you see why the computer is slow.",
        ),
        usa: &[
            ("Elige qué datos quieres ver y si salen en gráficas, anillos o barras.", "Choose which figures to show and whether they appear as graphs, rings or bars."),
            ("Haz doble clic en él para abrir el Administrador de tareas.", "Double-click it to open Task Manager."),
        ],
        ojo: Some(("No enseña la temperatura: Windows no se la da a los programas sin instalar un controlador.", "It doesn't show temperature: Windows doesn't give it to programs without installing a driver.")),
    },
    Explicado {
        nombre: "Diagnóstico",
        sirve: (
            "Vigila el equipo y te avisa en palabras sencillas si algo va mal: poco espacio, memoria llena, batería baja o falta de red.",
            "Watches the computer and tells you in plain words if something is wrong: low space, full memory, low battery or no network.",
        ),
        usa: &[
            ("Déjalo en el escritorio y míralo de vez en cuando: si todo va bien, lo dice.", "Leave it on the desktop and glance at it now and then: if all is well, it says so."),
            ("Haz doble clic en él para abrir el Administrador de tareas.", "Double-click it to open Task Manager."),
        ],
        ojo: Some(("Solo avisa: no borra ni cierra nada por su cuenta.", "It only warns: it never deletes or closes anything by itself.")),
    },
    Explicado {
        nombre: "Correo",
        sirve: (
            "Enseña tus últimos mensajes y cuántos tienes sin leer, sin abrir el navegador.",
            "Shows your latest messages and how many are unread, without opening the browser.",
        ),
        usa: &[
            ("Añade el widget y escribe tu dirección de Gmail, iCloud o Yahoo.", "Add the widget and type your Gmail, iCloud or Yahoo address."),
            ("Usa una clave de aplicación, no tu contraseña. Se crea en la página de tu cuenta.", "Use an app password, not your own. You create it on your account's page."),
            ("Pulsa un mensaje para abrirlo en el navegador.", "Click a message to open it in the browser."),
        ],
        ojo: Some(("Hotmail y Outlook todavía no funcionan. Solo lee quién escribe, el asunto y la fecha: no borra ni marca nada como leído.", "Hotmail and Outlook don't work yet. It only reads sender, subject and date: it doesn't delete or mark anything as read.")),
    },
    Explicado {
        nombre: "Baterías",
        sirve: (
            "Enseña la batería de cada aparato Bluetooth conectado, como auriculares, ratón o mando, y la de este equipo.",
            "Shows the battery of every connected Bluetooth device, such as headphones, mouse or controller, and of this computer.",
        ),
        usa: &[
            ("Conecta el aparato como siempre: aparece solo en menos de un minuto.", "Connect the device as usual: it shows up by itself in under a minute."),
            ("También puede ir en la barra: enciende «Batería de los aparatos Bluetooth» en Barra de tareas.", "It can also go on the bar: turn on «Bluetooth device batteries» in Taskbar."),
        ],
        ojo: Some(("Algunos aparatos no le dicen a Windows cuánta batería tienen: salen con una raya.", "Some devices don't tell Windows how much battery they have: they show a dash.")),
    },
    Explicado {
        nombre: "Fondos",
        sirve: (
            "Pone un vídeo, un GIF o una imagen detrás de tus iconos. También usa los fondos que tengas de Wallpaper Engine y de Lively Wallpaper, sin abrir esos programas.",
            "Puts a video, a GIF or an image behind your icons. It also uses the wallpapers you have from Wallpaper Engine and Lively Wallpaper, without opening those programs.",
        ),
        usa: &[
            ("Elige un archivo tuyo o pulsa uno de la lista.", "Choose a file of yours or click one from the list."),
            ("En «Pantalla de bloqueo» cambias la imagen de Windows, solo con imágenes. Se pone al elegirla.", "In “Lock screen” you change the Windows picture, images only. It is set as soon as you pick it."),
            ("Con el + añades más carpetas: las tuyas o las de otro programa de fondos.", "The + adds more folders: yours or those of another wallpaper program."),
            ("Se detiene solo cuando algo lo tapa a pantalla completa y, si quieres, con batería.", "It stops by itself when something covers it full screen and, if you like, on battery."),
        ],
        ojo: Some(("En las escenas aún no salen los textos ni los personajes articulados. Cierra Wallpaper Engine para no gastar el doble.", "Scenes don't show texts or jointed characters yet. Close Wallpaper Engine so you don't use twice the memory.")),
    },
    Explicado {
        nombre: "Emergentes",
        sirve: (
            "Son paneles que aparecen un momento y se van solos: con la canción, el volumen, las notificaciones y lo que le pasa al equipo.",
            "Panels that appear for a moment and leave by themselves: with the song, the volume, notifications and what happens to your PC.",
        ),
        usa: &[
            ("Pulsa las que quieras: se encienden y se apagan por separado. Hay notificaciones, mayúsculas, brillo, batería, memorias USB, internet y Bluetooth.", "Click the ones you want: each one turns on and off by itself. There are notifications, Caps Lock, brightness, battery, USB drives, internet and Bluetooth."),
            ("Un clic en una notificación abre su programa.", "Click a notification to open its program."),
            ("Deja el ratón encima para que no se vayan, o ciérralos con la X.", "Keep the mouse over them so they stay, or close them with the X."),
            ("En el del volumen, arrastra la barra o usa la rueda. Toca el altavoz para silenciar.", "On the volume one, drag the bar or use the wheel. Click the speaker to mute."),
            ("Con «Personalizar posición» los arrastras al sitio que quieras y pulsas «Guardar».", "With “Customize position” you drag them wherever you want and press “Save”."),
        ],
        ojo: Some(("No salen con un juego o un vídeo a pantalla completa. Las notificaciones no llevan botones: las alarmas y Enlace Móvil se dejan a Windows.", "They don't show over a full-screen game or video. Notifications have no buttons: alarms and Phone Link are left to Windows.")),
    },
    Explicado {
        nombre: "Barra al estilo de Windows 10",
        sirve: (
            "Cambia la barra de Windows por una de Desktyle, con Inicio en la esquina y un panel separado para red, Bluetooth, sonido, batería y calendario.",
            "Replaces the Windows taskbar with a Desktyle one, with Start in the corner and a separate panel for network, Bluetooth, sound, battery and calendar.",
        ),
        usa: &[
            ("Actívala y elige si los programas van en el centro o a la izquierda.", "Turn it on and choose whether programs go in the center or on the left."),
            ("Pulsa un icono junto al reloj para abrir su panel. En el de sonido cambias de altavoz y el volumen de cada programa.", "Click an icon next to the clock to open its panel. In the sound one you change the speaker and each program's volume."),
            ("Con el botón derecho en un programa salen sus tareas y lo último que abriste con él, y lo anclas o lo cierras. Arrastra los anclados para ordenarlos.", "Right-click a program for its tasks and the last things you opened with it, and to pin or close it. Drag the pinned ones to reorder them."),
            ("Con el botón derecho en un hueco ordenas las ventanas abiertas o vuelves a la barra de Windows.", "Right-click an empty spot to arrange the open windows or go back to the Windows taskbar."),
        ],
        ojo: Some(("Por ahora sale solo en la pantalla principal. La de Windows vuelve al apagarla, al cerrar Desktyle o si algo falla.", "For now it only shows on the main screen. The Windows one comes back when you turn it off, close Desktyle or if something fails.")),
    },
    Explicado {
        nombre: "Barra de tareas",
        sirve: (
            "Aprovecha el hueco libre de la barra de Windows para enseñar lo que suena, el procesador y la memoria, la velocidad de la red y tus correos sin leer.",
            "Uses the free space of the Windows taskbar to show what's playing, processor and memory, network speed and unread mail.",
        ),
        usa: &[
            ("En «La barra de Windows» centras sus iconos y enseñas u ocultas el buscador y la Vista de tareas, sin ir a la Configuración.", "Under “The Windows taskbar” you center its icons and show or hide search and Task view, without going to Settings."),
            ("Actívala y elige qué enseña, en qué lado y con qué ancho.", "Turn it on and choose what it shows, on which side and how wide."),
            ("En «Botón de Inicio» cambias el icono de Windows y su color, con un dibujo de la lista o con un PNG, ICO o JPG tuyo.", "Under “Start button” you change the Windows icon and its color, with a drawing from the list or your own PNG, ICO or JPG."),
            ("Pulsa la canción para ver el panel grande. La rueda cambia el volumen.", "Click the song to see the big panel. The wheel changes the volume."),
            ("Pulsa los datos del equipo para abrir el Administrador de tareas.", "Click the computer figures to open Task Manager."),
        ],
        ojo: Some(("No sale con la barra en vertical ni en las barras de otros monitores.", "It doesn't show with a vertical taskbar or on other monitors' taskbars.")),
    },
    Explicado {
        nombre: "Menú de inicio",
        sirve: (
            "Es un menú propio con buscador, tus programas fijados, los últimos que has usado, carpetas y los botones de apagado.",
            "A menu of its own with search, your pinned programs, the last ones you used, folders and the power buttons.",
        ),
        usa: &[
            ("Enciende el módulo y ábrelo con la tecla Windows, con Ctrl + Alt + M o con el botón de Inicio de la barra de Desktyle.", "Turn the module on and open it with the Windows key, with Ctrl + Alt + M or with the Start button of the Desktyle taskbar."),
            ("Escribe el principio de un nombre o sus iniciales y pulsa Intro. Debajo de los programas salen, aparte, las opciones de Windows.", "Type the start of a name or its initials and press Enter. Windows settings show below the programs, in their own section."),
            ("Haz clic derecho en un programa para fijarlo arriba.", "Right-click a program to pin it at the top."),
            ("Abajo, un clic en Documentos, Descargas, Imágenes o Configuración enseña dentro del menú lo que hay. Doble clic lo abre.", "At the bottom, one click on Documents, Downloads, Pictures or Settings shows what's inside, right in the menu. Double-click opens it."),
            ("Con «Enseñar el teléfono al lado» salen la batería, los accesos y los avisos de tu móvil. Hace falta tenerlo en Enlace Móvil.", "“Show the phone beside it” adds your phone's battery, shortcuts and notifications. The phone has to be linked in Phone Link."),
            ("Arrastra archivos de ahí al escritorio o a un programa, y al revés: pulsa la tecla Windows sin soltar lo que llevas.", "Drag files from there to the desktop or a program, and the other way around: press the Windows key while dragging."),
        ],
        ojo: Some(("En la barra de Windows 11, el botón de Inicio sigue abriendo el menú de Windows. Para detectar la tecla Windows, Desktyle ve pasar las teclas, pero no guarda ninguna; algún antivirus puede avisar.", "On the Windows 11 taskbar, the Start button still opens the Windows menu. To detect the Windows key, Desktyle sees keys go by, but stores none; some antivirus may warn you.")),
    },
    Explicado {
        nombre: "Dock",
        sirve: (
            "Es una tira de iconos en un borde de la pantalla, con tus programas favoritos y los que tienes abiertos.",
            "A strip of icons on one edge of the screen, with your favorite programs and the ones you have open.",
        ),
        usa: &[
            ("Un clic abre el programa, lo trae delante o lo minimiza.", "One click opens the program, brings it forward or minimizes it."),
            ("Arrastra encima un programa, una carpeta o un archivo para fijarlo.", "Drag a program, a folder or a file onto it to pin it."),
            ("Haz clic derecho en un icono para ver sus ventanas.", "Right-click an icon to see its windows."),
            ("Déjalo siempre abierto, o que se esconda siempre o solo cuando estorba.", "Keep it always open, or let it hide always or only when it's in the way."),
            ("Con «Ocultar la barra de tareas» te quedas solo con el dock.", "“Hide the taskbar” leaves you with just the dock."),
        ],
        ojo: Some(("La barra vuelve sola si apagas el dock, si lo dejas sin programas fijados o si cierras Desktyle.", "The taskbar comes back by itself if you turn off the dock, leave it with no pinned programs or close Desktyle.")),
    },
    Explicado {
        nombre: "Cursores",
        sirve: (
            "Cambia el puntero del ratón por otro con la forma, el tamaño y los colores que elijas.",
            "Changes the mouse pointer for another with the shape, size and colors you choose.",
        ),
        usa: &[
            ("Enciende «Usar los cursores de Desktyle» y elige una de las tres formas.", "Turn on “Use Desktyle's cursors” and choose one of the three shapes."),
            ("Cambia el relleno, el borde y el color que sale al esperar.", "Change the fill, the border and the color shown while waiting."),
            ("En «Efectos del ratón» elige un conjunto ya hecho, o uno para el clic y otro para el movimiento. Funcionan también con el puntero de Windows.", "Under “Mouse effects”, pick a ready-made set, or one effect for clicks and another for movement. They also work with the Windows pointer."),
            ("Cada efecto guarda sus colores: uno, dos o varios. A los de varios se les puede poner un tono encima.", "Each effect keeps its own colors: one, two or many. Those with many can take a tint on top."),
        ],
        ojo: Some(("Al apagarlos o salir de Desktyle vuelven los tuyos. Algunos juegos usan sus propios cursores y no cambian.", "Turning them off or closing Desktyle brings yours back. Some games use their own cursors and won't change.")),
    },
    Explicado {
        nombre: "Efectos en las ventanas",
        sirve: (
            "Ayudan a ver qué ventana estás usando: le ponen un borde de color, oscurecen lo de detrás o la vuelven transparente al moverla.",
            "They help you see which window you are using: a colored border, darker surroundings, or transparency while you move it.",
        ),
        usa: &[
            ("Enciende solo los que quieras: cada uno va por separado.", "Turn on only the ones you want: each is separate."),
            ("El borde puede tener un color fijo o ir cambiando.", "The border can have a fixed color or keep changing."),
        ],
        ojo: Some(("El borde de color necesita Windows 11. Algún programa con marco propio puede no enseñarlo.", "The colored border needs Windows 11. Some programs with their own frame may not show it.")),
    },
    Explicado {
        nombre: "Animaciones",
        sirve: (
            "Hacen que las ventanas entren y salgan con movimiento al abrirlas, restaurarlas o minimizarlas.",
            "Make windows come and go with motion when you open, restore or minimize them.",
        ),
        usa: &[
            ("Elige un movimiento para cada momento, y su duración, recorrido y ritmo.", "Choose a motion for each moment, and its duration, distance and pace."),
            ("Pulsa «Probar en esta ventana» para verla antes de decidir.", "Press “Try it on this window” to see it before deciding."),
            ("En «Excepciones» escribe los programas que no quieres que se animen.", "In “Exceptions” type the programs you don't want animated."),
        ],
        ojo: Some(("Al cerrar una ventana no hay animación.", "There is no animation when closing a window.")),
    },
    Explicado {
        nombre: "Marco de las ventanas",
        sirve: (
            "Cambia el marco de las ventanas de tus programas: el color del título y del texto, las esquinas y el material.",
            "Changes the frame of your programs' windows: title and text color, corners and material.",
        ),
        usa: &[
            ("Enciende «Vestir las ventanas» y elige un color, Mica o Acrílico.", "Turn on “Dress the windows” and choose a color, Mica or Acrylic."),
            ("Elige las esquinas: rectas, pequeñas o redondas.", "Choose the corners: square, small or round."),
            ("Si quieres, pon otro color en las ventanas que no estás usando.", "If you like, set another color for the windows you aren't using."),
        ],
        ojo: Some(("Necesita Windows 11. En los navegadores y otros programas con título propio solo cambian las esquinas.", "It needs Windows 11. In browsers and other programs with their own title, only the corners change.")),
    },
    Explicado {
        nombre: "Iconos",
        sirve: (
            "Cambia los iconos que ves en los contenedores, el menú de inicio y el dock. Los de Windows no se tocan.",
            "Changes the icons you see in containers, the start menu and the dock. Windows' own icons are untouched.",
        ),
        usa: &[
            ("Elige una carpeta con imágenes .png o .ico que se llamen como cada programa, por ejemplo «Chrome.png».", "Choose a folder with .png or .ico images named after each program, for example “Chrome.png”."),
            ("Si quieres, ponles una placa de color detrás o un tinte.", "If you like, put a colored plate behind them or a tint."),
            ("Para cambiar uno solo, haz clic derecho en él y elige «Cambiar icono en Desktyle…».", "To change just one, right-click it and choose “Change icon in Desktyle…”."),
        ],
        ojo: None,
    },
    Explicado {
        nombre: "Sonidos",
        sirve: (
            "Cambia los sonidos de Windows, como el de un aviso o un error, por un juego ya hecho o por los tuyos.",
            "Replaces Windows sounds, such as a notice or an error, with a ready-made set or your own.",
        ),
        usa: &[
            ("Enciende «Usar mis sonidos» y pulsa uno de los tres juegos.", "Turn on “Use my sounds” and click one of the three sets."),
            ("Para cambiar uno solo, púlsalo en la lista y elige un archivo .wav.", "To change just one, click it in the list and choose a .wav file."),
        ],
        ojo: Some(("Los que tenías se guardan y vuelven al apagarlo o al salir de Desktyle.", "The ones you had are kept and come back when you turn this off or close Desktyle.")),
    },
    Explicado {
        nombre: "Presets",
        sirve: (
            "Guarda cómo tienes todo ahora: aspecto, barras, ventanas, fondo, iconos, cursores y sonidos. Cada uno sale con su dibujo, su nombre y su fecha, y vuelve con un clic.",
            "Saves how everything looks now: look, bars, windows, background, icons, cursors and sounds. Each one shows its picture, name and date, and comes back with a click.",
        ),
        usa: &[
            ("Pulsa «Guardar el actual» y escribe un nombre. Lo que no quieras que lleve, apágalo antes en «Qué guarda».", "Press “Save the current one” and type a name. Turn off what you don't want in it first, under “What it saves”."),
            ("Pulsa uno para ponerlo. Ctrl + Z devuelve lo que tenías.", "Click one to apply it. Ctrl + Z brings back what you had."),
            ("Los tres puntos sirven para cambiarle el nombre, actualizarlo, exportarlo o quitarlo.", "The three dots let you rename it, update it, export it or remove it."),
            ("Con «Importar…» pones el de otra persona o un tema de Windows (.theme, .themepack). De las pieles de WindowBlinds (.wba) solo salen los colores del título.", "“Import…” loads someone else's or a Windows theme (.theme, .themepack). From WindowBlinds skins (.wba) only the title colors are used."),
        ],
        ojo: Some(("No incluye tus contenedores ni los nombres de tus archivos. Al exportarlo, el fondo no va dentro.", "It doesn't include your containers or the names of your files. When exported, the background is left out.")),
    },
    Explicado {
        nombre: "Copias",
        sirve: (
            "Guarda cómo tienes montado Desktyle para poder volver atrás si algo no te convence.",
            "Saves how you have Desktyle set up so you can go back if something doesn't convince you.",
        ),
        usa: &[
            ("Pulsa «Guardar copia ahora» antes de un cambio grande.", "Press “Back up now” before a big change."),
            ("Para volver, busca la fecha en la lista y pulsa «Restaurar».", "To go back, find the date in the list and press “Restore”."),
            ("Desktyle también hace una automática cada día que cambias algo.", "Desktyle also makes one automatically each day you change something."),
        ],
        ojo: Some(("Guarda la distribución, las reglas y el aspecto, no tus archivos.", "It saves the layout, the rules and the look, not your files.")),
    },
    Explicado {
        nombre: "Configuración",
        sirve: (
            "Tiene lo que afecta a todo el programa: las animaciones, el idioma y las actualizaciones.",
            "Holds what affects the whole program: animations, language and updates.",
        ),
        usa: &[
            ("Enciende o apaga las animaciones.", "Turn animations on or off."),
            ("Elige español o inglés.", "Choose Spanish or English."),
            ("Decide si quieres un aviso cuando haya una versión nueva.", "Decide whether you want a notice when there is a new version."),
        ],
        ojo: Some(("El modo oscuro o claro está en Aspecto general.", "Dark or light mode is in General look.")),
    },
];

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_tarjeta_tiene_su_explicacion() {
        let ajustes = include_str!("win/ajustes.rs");
        let tarjetas = ajustes.split("fn tarjetas()").nth(1).unwrap().split("\nfn ").next().unwrap();
        let nombres: Vec<&str> = tarjetas.lines().filter(|l| l.contains("(Seccion::")).filter_map(|l| l.split('"').nth(1)).collect();
        assert_eq!(nombres, TODO.iter().map(|e| e.nombre).collect::<Vec<_>>());
        assert!(TODO.iter().all(|e| !e.usa.is_empty()));
    }
}
