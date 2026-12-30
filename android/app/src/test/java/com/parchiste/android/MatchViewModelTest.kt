package com.parchiste.android

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class MatchViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val game = FakeGame()
    private val engine = FakeEngine(game)
    private val file = FakeFile()
    private val match by lazy { MatchViewModel(SavedMatch(file), engine, dispatcher) }

    private val playing get() = match.state.value as MatchState.Playing

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun TestScope.start() {
        match.start(CONFIG, 6u, emptyList(), dark = false)
        runCurrent()
    }

    @Test
    fun `a match loads in the background and then shows its view`() = runTest {
        game.next = viewOf("first")
        match.start(CONFIG, 6u, emptyList(), dark = false)
        assertEquals(MatchState.Loading, match.state.value)
        runCurrent()
        assertEquals("first", playing.view.message)
        assertEquals(15u, playing.info.keyPrice)
    }

    @Test
    fun `what the library rejects is shown and can be closed`() = runTest {
        engine.error = "too many players"
        start()
        assertEquals(MatchState.Failed("too many players"), match.state.value)
        match.leave()
        assertEquals(MatchState.Closed, match.state.value)
    }

    @Test
    fun `an action does not make the main thread wait, and no other starts until it is done`() =
        runTest {
            start()
            game.next = viewOf("moved")
            match.clickPawn(3u)
            match.act("roll 7")
            assertEquals("", playing.view.message)
            runCurrent()
            assertEquals("moved", playing.view.message)
            assertEquals(listOf("click 3"), game.calls)
            match.act("roll 7")
            runCurrent()
            assertEquals(listOf("click 3", "act roll 7"), game.calls)
        }

    @Test
    fun `nothing can be done while a pawn is on its way`() = runTest {
        game.next = viewOf("before")
        start()
        game.next = viewOf("after", goesOn = true, moves = listOf(move()))
        match.act("roll 1")
        runCurrent()
        val moving = playing.moving!!
        assertEquals(280, moving.durationMs)
        assertFalse(playing.goesOn)
        // Who moved it, with their roll, over what was there before.
        val shown = playing.shown
        assertEquals(listOf("before", "#000002", 2u), listOf(shown.message, shown.turnColor, shown.roll))

        match.act("roll 2")
        runCurrent()
        assertEquals(listOf("act roll 1"), game.calls)

        match.movesShown(MovingPawns(listOf(move()), viewOf()))
        assertEquals("another one", moving, playing.moving)
        match.movesShown(moving)
        assertNull(playing.moving)
        assertEquals("after", playing.shown.message)
        assertTrue(playing.goesOn)
    }

    @Test
    fun `the game goes on by itself after the delay, only while it is watched`() = runTest {
        game.next = viewOf(goesOn = true)
        start()
        val watching = launch { match.playOn() }
        advanceTimeBy(1000)
        assertEquals(emptyList<String>(), game.calls)
        runCurrent()
        assertEquals(listOf("go on"), game.calls)
        advanceTimeBy(2001)
        assertEquals(3, game.calls.size)

        watching.cancel()
        advanceTimeBy(10_000)
        assertEquals(3, game.calls.size)

        // It stops by itself when a player has to choose.
        game.next = viewOf(goesOn = false)
        val again = launch { match.playOn() }
        advanceTimeBy(10_000)
        assertEquals(4, game.calls.size)
        again.cancel()
    }

    @Test
    fun `the first save asks nothing, and leaving a saved match neither`() = runTest {
        start()
        assertFalse(match.canResume)
        match.save()
        runCurrent()
        assertEquals("Game saved", match.messages.first())
        assertEquals("start", file.text)
        assertTrue(match.canResume)
        match.leave()
        runCurrent()
        assertEquals(MatchState.Closed, match.state.value)
    }

    @Test
    fun `leaving asks first if something would be lost`() = runTest {
        start()
        match.leave()
        runCurrent()
        assertEquals(Question.LEAVE, playing.question)
        match.answer(yes = false)
        assertNull(playing.question)
        match.leave()
        runCurrent()
        match.answer(yes = true)
        assertEquals(MatchState.Closed, match.state.value)
    }

    @Test
    fun `replacing another saved match asks first`() = runTest {
        file.text = "another"
        start()
        match.save()
        runCurrent()
        assertEquals(Question.REPLACE_SAVED, playing.question)
        match.answer(yes = false)
        runCurrent()
        assertEquals("another", file.text)

        match.save()
        runCurrent()
        match.answer(yes = true)
        runCurrent()
        assertEquals("start", file.text)
    }

    @Test
    fun `a resumed match is saved again without asking`() = runTest {
        file.text = "saved"
        match.resume(dark = true)
        runCurrent()
        match.act("roll 1")
        match.save()
        runCurrent()
        assertNull(playing.question)
        assertEquals("after act roll 1", file.text)
    }

    @Test
    fun `a match that cannot be written keeps the one saved before`() = runTest {
        file.text = "saved"
        match.resume(dark = false)
        runCurrent()
        file.isFull = true
        match.save()
        runCurrent()
        assertEquals("The game could not be saved", match.messages.first())
        assertEquals("saved", file.text)
    }

    @Test
    fun `an ability is picked before the match or in it, where it cannot be left`() = runTest {
        file.text = "start"
        game.next = viewOf(draft = draftOf(inMatch = true))
        start()
        assertTrue(playing.picking)
        match.leave()
        runCurrent()
        assertTrue(playing.picking)

        game.next = viewOf(draft = draftOf(inMatch = false))
        match.pickAbility(0u, "Rocket")
        runCurrent()
        assertTrue(playing.picking)
        match.leave()
        runCurrent()
        assertEquals(Question.LEAVE, playing.question)
    }

    @Test
    fun `an action that ends after its match was closed changes nothing`() = runTest {
        start()
        match.act("roll 1")
        match.close()
        runCurrent()
        assertEquals(MatchState.Closed, match.state.value)
        // And the next match can be played.
        start()
        match.act("roll 2")
        runCurrent()
        assertEquals("act roll 2", game.calls.last())
    }
}
