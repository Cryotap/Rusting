package dev.rusting.screen;

import static org.lwjgl.glfw.GLFW.*;
import static org.lwjgl.opengl.GL33C.*;

import org.lwjgl.opengl.GL;

/**
 * A first test of the road Minecraft's drawing takes on a phone: Java, LWJGL,
 * our GLFW, then the renderer that turns desktop OpenGL into OpenGL ES.
 */
public final class Screen {
    private static final String VERTEX = """
        #version 150
        uniform float turn;
        uniform float aspect;
        in vec2 spot;
        in vec3 tint;
        out vec3 colour;
        void main() {
            float c = cos(turn), s = sin(turn);
            vec2 at = mat2(c, s, -s, c) * spot;
            gl_Position = vec4(at.x / aspect, at.y, 0.0, 1.0);
            colour = tint;
        }
        """;

    private static final String FRAGMENT = """
        #version 150
        in vec3 colour;
        out vec4 result;
        void main() {
            result = vec4(colour, 1.0);
        }
        """;

    private Screen() {}

    public static void main(String[] args) {
        if (!glfwInit()) {
            throw new IllegalStateException("GLFW did not start");
        }
        long window = glfwCreateWindow(1280, 720, "Rusting", 0, 0);
        if (window == 0) {
            throw new IllegalStateException("no window");
        }
        glfwMakeContextCurrent(window);
        GL.createCapabilities();
        System.out.println("OpenGL " + glGetString(GL_VERSION) + " on " + glGetString(GL_RENDERER));

        int program = link();
        int turn = glGetUniformLocation(program, "turn");
        int aspect = glGetUniformLocation(program, "aspect");
        glBindVertexArray(glGenVertexArrays());
        glBindBuffer(GL_ARRAY_BUFFER, glGenBuffers());
        // three corners, each a place then a colour
        glBufferData(GL_ARRAY_BUFFER, new float[] {
            0.0f, 0.7f, 1.0f, 0.45f, 0.1f,
            -0.6f, -0.35f, 0.85f, 0.25f, 0.05f,
            0.6f, -0.35f, 1.0f, 0.8f, 0.3f,
        }, GL_STATIC_DRAW);
        glEnableVertexAttribArray(0);
        glVertexAttribPointer(0, 2, GL_FLOAT, false, 20, 0);
        glEnableVertexAttribArray(1);
        glVertexAttribPointer(1, 3, GL_FLOAT, false, 20, 8);

        int[] width = new int[1];
        int[] height = new int[1];
        double[] x = new double[1];
        double[] y = new double[1];
        while (!glfwWindowShouldClose(window)) {
            glfwGetFramebufferSize(window, width, height);
            glViewport(0, 0, width[0], height[0]);
            glClearColor(0.08f, 0.07f, 0.07f, 1.0f);
            glClear(GL_COLOR_BUFFER_BIT);
            glUseProgram(program);
            glUniform1f(turn, (float) glfwGetTime());
            glUniform1f(aspect, (float) width[0] / Math.max(1, height[0]));
            glDrawArrays(GL_TRIANGLES, 0, 3);
            if (glfwGetMouseButton(window, GLFW_MOUSE_BUTTON_LEFT) == GLFW_PRESS) {
                glfwGetCursorPos(window, x, y);
                int side = height[0] / 8;
                glEnable(GL_SCISSOR_TEST);
                glScissor((int) x[0] - side / 2, height[0] - (int) y[0] - side / 2, side, side);
                glClearColor(1.0f, 1.0f, 1.0f, 1.0f);
                glClear(GL_COLOR_BUFFER_BIT);
                glDisable(GL_SCISSOR_TEST);
            }
            glfwSwapBuffers(window);
            glfwPollEvents();
        }
    }

    private static int link() {
        int program = glCreateProgram();
        glAttachShader(program, compile(GL_VERTEX_SHADER, VERTEX));
        glAttachShader(program, compile(GL_FRAGMENT_SHADER, FRAGMENT));
        glBindAttribLocation(program, 0, "spot");
        glBindAttribLocation(program, 1, "tint");
        glLinkProgram(program);
        if (glGetProgrami(program, GL_LINK_STATUS) == GL_FALSE) {
            throw new IllegalStateException("link: " + glGetProgramInfoLog(program));
        }
        return program;
    }

    private static int compile(int kind, String source) {
        int shader = glCreateShader(kind);
        glShaderSource(shader, source);
        glCompileShader(shader);
        if (glGetShaderi(shader, GL_COMPILE_STATUS) == GL_FALSE) {
            throw new IllegalStateException("shader: " + glGetShaderInfoLog(shader));
        }
        return shader;
    }
}
